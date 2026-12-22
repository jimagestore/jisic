# List the commands.
default:
    @just --list

# Install the packages of the web page.
install:
    cd svelte && npm install

# Run the server and the web page with live reload. Open http://localhost:5173
[parallel]
dev: server web

[private]
[working-directory: 'rust']
server:
    cargo run -- --seed seed/

[private]
[working-directory: 'svelte']
web:
    npm run dev

# Build one binary with the web page inside: rust/target/release/jisic
build:
    cd svelte && npm run build
    cd rust && cargo build --release

# Offline tests and checks.
test:
    cd rust && cargo test
    cd svelte && npm run check && npm test

# Tests that call the real APIs. Keys come from the environment or rust/.env.
test-live:
    cd rust && cargo test -- --ignored
