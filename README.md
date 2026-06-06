# Inventory PWA

A lightweight, static-hosted inventory management PWA built with Rust, Leptos, Trunk, Bulma, Supabase, and IndexedDB.

## Local Development

1. Install the WASM target:
   ```sh
   rustup target add wasm32-unknown-unknown
   ```
2. Install Trunk:
   ```sh
   cargo install trunk
   ```
3. Copy `.env.example` to `.env` and fill in your Supabase project values.
4. Run the app:
   ```sh
   trunk serve
   ```

## Supabase Setup

Run [supabase/schema.sql](./supabase/schema.sql) in the Supabase SQL editor. Then [enable Google as an auth provider](https://supabase.com/docs/guides/auth/social-login/auth-google) and add your local and GitHub Pages URLs as allowed redirect URLs.

The app reads these compile-time environment variables:

- `SUPABASE_URL`
- `SUPABASE_ANON_KEY`
- `SUPABASE_AUTH_EXTERNAL_GOOGLE_CLIENT_ID`
- `SUPABASE_AUTH_EXTERNAL_GOOGLE_CLIENT_SECRET`

For GitHub Pages, set them in your build environment before running `trunk build --release --public-url /inventory/`.

## GitHub Pages Deployment

The workflow in [.github/workflows/pages.yml](./.github/workflows/pages.yml) builds `dist` and deploys it with GitHub Pages.

1. Set **Pages -> Build and deployment -> Source** to **GitHub Actions**.
2. Add repository secrets for `SUPABASE_URL` and `SUPABASE_ANON_KEY`.
3. Add `https://[your-username].github.io/inventory/` to the Supabase auth redirect URLs.
