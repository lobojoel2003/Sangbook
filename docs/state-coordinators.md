# For state ginseng coordinators

Sangbook keeps each state's rules in one JSON file, `rules/states/XX.json`,
licensed Apache-2.0. Dealers' apps check every purchase against it. If your
state's file is wrong or out of date, you can fix it without writing code.

## What a rules file contains

| Section | What it controls |
|---|---|
| `season.harvest` | The digging season. Used to check the month the digger reports. |
| `season.green_purchase`, `season.dry_purchase` | When dealers may buy uncertified green or dry roots. Purchases outside are blocked. |
| `digger` | Whether diggers need a license or permit, a minimum age, photo ID. |
| `land` | Landowner permission (and whether it must be written, and for how long), state land and national forest access. |
| `plant` | Minimum plant age and prongs, seed planting; printed in the seller's statement. |
| `records` | Required purchase-record fields, retention years, the form layout, and whether the state issues serial-numbered forms. |
| `certification` | Who certifies, deadlines, when weight receipts are needed, fees, the typical green-to-dry ratio. |
| `reporting` | Annual report name and due date, periodic reports, online portal. |
| `dealer` | Dealer license expiry and fees. |
| `out_of_state` | Whether roots from other states need the origin state's certificate. |
| `counties` | Pick list for county of harvest. |
| `severity_overrides` | Make a check stricter or softer, e.g. `{ "ID_EXPIRED": "warn" }`. |
| `sources`, `verification` | Where the rules come from and who confirmed them. |

Dates are `MM-DD`. A window whose end is earlier than its start runs past New
Year (`{"start": "09-15", "end": "03-31"}`). For a date that moves each year,
write a weekday rule: `sat>=09-01` is the first Saturday on or after Sep 1,
and `sat>=09-01+14` is two weeks after it.

## Making a correction

1. Copy your state's file, or start from it in the repository.
2. Edit it. Editors such as VS Code validate it automatically against
   `rules/schema/state-rules.schema.json` through the `$schema` line.
3. Raise `version` (for example `2026.12.0` → `2027.1.0`). Sangbook only uses
   a file whose version is newer than the one it has.
4. Update `sources`, and set `verification` to:

   ```json
   "verification": { "status": "verified", "last_reviewed": "2027-01-15", "reviewed_by": "Name, Title, Agency" }
   ```

   Only a state program should mark its file `verified`. Season checks in a
   verified file can no longer be overridden by dealers.

5. Check it with the command-line tool from any release:

   ```bash
   sangbook rules validate rules
   ```

6. Either open a pull request, or send the file to your dealers: they install
   it from *Settings → State rules → Install rules file*. The next Sangbook
   release will include it for everyone.

## Forms

`rules/forms/*.json` describe where each label and value is printed, in
millimetres from the top-left of the page, with one page per copy. To line a
form up with your official stock, adjust the `x` and `y` of its elements and
raise its `version`. Bindings such as `purchase.serial`, `digger.full_name` or
`dealer.license_no` choose what is printed; see the existing layouts and
`rules/schema/form-layout.schema.json`.

If your state issues pre-numbered forms, set `"serial_source": "state_issued"`
and a `serial_format` such as `"{seq:05}"`. Dealers then enter each block of
numbers they receive and Sangbook uses them in order.
