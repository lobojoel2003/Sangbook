# Sangbook state rules

Open, versioned data describing each U.S. state's wild American ginseng
rules for dealers, and the layouts of the forms Sangbook prints. Licensed
under the [Apache License 2.0](LICENSE), separately from the Sangbook app.

- `states/XX.json` — one file per state approved to export wild ginseng.
- `forms/*.json` — printable form layouts.
- `schema/` — JSON Schemas for both (editors validate files automatically).

Every file currently has `verification.status: "draft"`: compiled from the
sources listed in it, not yet confirmed by the state program. See
[docs/state-coordinators.md](../docs/state-coordinators.md) to correct or
verify a state.

Validate everything with:

```bash
sangbook rules validate rules
```
