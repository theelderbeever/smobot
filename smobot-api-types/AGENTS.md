# smobot-api-types

Extends the root guidance for `smobot-api-types`.

- No axum or other server dependencies; clients depend on this crate.
- These types are the API contract. Changing a field's name, type or presence breaks clients:
  add fields as optional, and version the route (`/v2`) for breaking changes.
