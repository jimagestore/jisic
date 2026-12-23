# CLAUDE.md

## Code language

- Do not use Vietnamese in code. Use simple English for identifiers, comments, log messages, error messages and commit messages.

## Design documents (required)

- Before any work on this project, always ask the user where the design file and the technical design document are.
- They can be in any format the AI can read (for example a Claude artifact, Google Doc, Confluence page, Figma file, Markdown or PDF file).
- This is a hard requirement. Do not start work until you have both documents and have read them.

## Changelog (required)

- Before any work, read `CHANGELOG.md`. It says which version of each document the code implements, what is missing and where the code differs on purpose.
- Compare the current documents with those versions, as described there, to find what is new.
- Update `CHANGELOG.md` in the same commit as every change in behavior or in the documents.
- `CHANGELOG.md` has the links of the last used documents. Still ask the user whether they are the right ones.
