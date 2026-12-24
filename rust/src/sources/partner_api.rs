//! Shopify Partner API: raw app events.

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Limiters, SourceError, raw_answer, send};
use crate::apps::AppConfig;
use crate::db::to_text;
use crate::state::AppState;

/// Largest page the API accepts (a bigger one fails with INVALID_PAGE_SIZE).
const PAGE_SIZE: u32 = 100;
const ATTEMPTS: u32 = 5;

/// Event types that carry a charge.
const CHARGE_EVENTS: [&str; 14] = [
    "OneTimeChargeAccepted",
    "OneTimeChargeActivated",
    "OneTimeChargeDeclined",
    "OneTimeChargeExpired",
    "SubscriptionApproachingCappedAmount",
    "SubscriptionCappedAmountUpdated",
    "SubscriptionChargeAccepted",
    "SubscriptionChargeActivated",
    "SubscriptionChargeCanceled",
    "SubscriptionChargeDeclined",
    "SubscriptionChargeExpired",
    "SubscriptionChargeFrozen",
    "SubscriptionChargeUnfrozen",
    "UsageChargeApplied",
];

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiEvent {
    #[serde(rename = "type")]
    pub event_type: String,
    pub occurred_at: String,
    pub shop: ApiShop,
    pub charge: Option<ApiCharge>,
    /// The whole object as the API sent it.
    #[serde(skip)]
    pub raw_json: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiShop {
    pub id: String,
    pub myshopify_domain: String,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ApiCharge {
    pub id: String,
    pub name: String,
    pub test: bool,
    pub amount: Option<ApiMoney>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiMoney {
    pub amount: String,
    pub currency_code: String,
}

#[derive(Debug, Default)]
pub struct EventsPage {
    pub events: Vec<ApiEvent>,
    /// Cursor of the next page, if there is one.
    pub next: Option<String>,
}

pub struct Client<'a> {
    http: &'a reqwest::Client,
    limiters: &'a Limiters,
    url: String,
    app_gid: String,
    token: &'a str,
}

impl<'a> Client<'a> {
    pub fn new(state: &'a AppState, config: &AppConfig, token: &'a str, version: &str) -> Self {
        Self {
            http: &state.http,
            limiters: &state.limiters,
            url: format!(
                "https://partners.shopify.com/{}/api/{version}/graphql.json",
                config.partner_id
            ),
            app_gid: format!("gid://partners/App/{}", config.partner_app_id),
            token,
        }
    }

    async fn query(&self, attempts: u32, query: &str, variables: Value) -> Result<Value, SourceError> {
        let body = json!({ "query": query, "variables": variables });
        let response = send(&self.limiters.partner_api, attempts, || {
            self.http
                .post(&self.url)
                .header("X-Shopify-Access-Token", self.token)
                .json(&body)
        })
        .await?;
        let status = response.status();
        let text = response.text().await?;
        let refused = |message: String| SourceError::Refused {
            message,
            raw: raw_answer(status, &text),
        };
        if status == 401 || status == 403 {
            return Err(SourceError::Unauthorized(raw_answer(status, &text)));
        }
        if status == 404 {
            return Err(refused("the API answered 404, check Partner ID and API version".into()));
        }
        if !status.is_success() {
            return Err(refused(format!("the API answered {status}")));
        }
        let mut answer: Value =
            serde_json::from_str(&text).map_err(|_| refused("the API answer is not JSON".into()))?;
        if let Some(error) = answer["errors"].as_array().and_then(|e| e.first()) {
            let message = error["message"].as_str().unwrap_or("unknown GraphQL error");
            let lower = message.to_lowercase();
            return Err(if lower.contains("retention") || lower.contains("too far in the past") {
                SourceError::PastRetention(message.to_owned())
            } else {
                refused(message.to_owned())
            });
        }
        let app = answer["data"]["app"].take();
        if app.is_null() {
            return Err(refused(
                "this partner account has no app with that Partner app ID".into(),
            ));
        }
        Ok(app)
    }

    /// Checks token, partner id and app id with a tiny query.
    pub async fn check(&self) -> Result<(), SourceError> {
        let query = "query($id: ID!) { app(id: $id) { id } }";
        self.query(2, query, json!({ "id": self.app_gid })).await?;
        Ok(())
    }

    /// One page of events between two times. Every event type is included.
    pub async fn fetch_events_page(
        &self,
        min: Option<DateTime<Utc>>,
        max: DateTime<Utc>,
        after: Option<&str>,
    ) -> Result<EventsPage, SourceError> {
        self.fetch(min, max, after, PAGE_SIZE).await
    }

    /// Whether any event exists up to `max`, with no lower limit.
    pub async fn has_events_before(&self, max: DateTime<Utc>) -> Result<bool, SourceError> {
        Ok(!self.fetch(None, max, None, 1).await?.events.is_empty())
    }

    async fn fetch(
        &self,
        min: Option<DateTime<Utc>>,
        max: DateTime<Utc>,
        after: Option<&str>,
        first: u32,
    ) -> Result<EventsPage, SourceError> {
        let fragments: String = CHARGE_EVENTS
            .iter()
            .map(|t| {
                format!("... on {t} {{ charge {{ id name test amount {{ amount currencyCode }} }} }} ")
            })
            .collect();
        let query = format!(
            "query($id: ID!, $first: Int!, $after: String, $min: DateTime, $max: DateTime) {{
               app(id: $id) {{
                 events(first: $first, after: $after, occurredAtMin: $min, occurredAtMax: $max) {{
                   pageInfo {{ hasNextPage }}
                   edges {{ cursor node {{ type occurredAt shop {{ id myshopifyDomain name }} {fragments} }} }}
                 }}
               }}
             }}"
        );
        let variables = json!({
            "id": self.app_gid, "first": first, "after": after,
            "min": min.map(to_text), "max": to_text(max),
        });
        let app = self.query(ATTEMPTS, &query, variables).await?;
        parse_page(&app["events"])
    }
}

fn parse_page(events: &Value) -> Result<EventsPage, SourceError> {
    let bad = |e: &dyn std::fmt::Display| SourceError::Other(format!("unexpected answer: {e}"));
    let edges = events["edges"]
        .as_array()
        .ok_or_else(|| bad(&"no events"))?;
    let parsed = edges
        .iter()
        .map(|edge| {
            let mut event = ApiEvent::deserialize(&edge["node"]).map_err(|e| bad(&e))?;
            event.raw_json = edge["node"].to_string();
            Ok(event)
        })
        .collect::<Result<Vec<_>, SourceError>>()?;
    let more = events["pageInfo"]["hasNextPage"].as_bool().unwrap_or(false);
    let next = match edges.last().and_then(|e| e["cursor"].as_str()) {
        Some(cursor) if more => Some(cursor.to_owned()),
        // Stopping here would silently lose events.
        None if more => return Err(bad(&"more pages but no cursor")),
        _ => None,
    };
    Ok(EventsPage {
        events: parsed,
        next,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_events_with_and_without_charge() {
        let page = parse_page(&json!({
            "pageInfo": {"hasNextPage": true},
            "edges": [
                {"cursor": "a", "node": {"type": "RELATIONSHIP_INSTALLED",
                    "occurredAt": "2026-12-22T19:09:11.000000Z",
                    "shop": {"id": "gid://partners/Shop/1", "myshopifyDomain": "a.myshopify.com", "name": "Shop A"}}},
                {"cursor": "b", "node": {"type": "SUBSCRIPTION_CHARGE_ACTIVATED",
                    "occurredAt": "2026-12-22T18:13:50.000000Z",
                    "shop": {"id": "gid://partners/Shop/2", "myshopifyDomain": "b.myshopify.com"},
                    "charge": {"id": "gid://shopify/AppSubscription/9", "name": "standard_2",
                        "test": false, "amount": {"amount": "7.99", "currencyCode": "USD"}}}}
            ]
        }))
        .unwrap();
        assert_eq!(page.next.as_deref(), Some("b"));
        assert!(page.events[0].charge.is_none());
        assert_eq!(page.events[0].shop.name.as_deref(), Some("Shop A"));
        assert_eq!(page.events[1].charge.as_ref().unwrap().name, "standard_2");
        assert!(page.events[1].raw_json.contains("currencyCode"));
        assert!(parse_page(&json!({})).is_err());
    }
}
