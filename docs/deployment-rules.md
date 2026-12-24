# Deployment rules

- Push to main deploys backend and website changes to prod, and builds the app and pushes it to the internal testing track. Backend deploys first, then the app.
- New backends (and anything the app loads, like hosted pages) must be backwards compatible with production apps. Add, don't remove. Have a minimum app version so old stuff can eventually go.
- Promote the app to production in Google Play, not in CI/CD. That way it's the same build I tested.
- Local push-to-phone is a differently named app (`.dev` suffix) on a non-production backend (laptop or staging). Never prod.
- If there is a staging environment, it is not controlled by CI/CD. I run it locally. Apply stage before merging infra changes.
- Use mise where possible, so deployments match local. CI calls the same mise tasks.
- Version numbers are automatic. Never bump them by hand.
- Roll back by reverting the commit on main.
