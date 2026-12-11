# Smart search in the file picker

- RFC: 0005
- Status: accepted
- Spec: [File picker overlay](../spec.md#file-picker-overlay)

## Summary

The file picker's search looks not only at the path but also into the `.cfg`:
station, device, start time, circuits and channels. Several words narrow the
result, in any order. Best matches come first, and the picker shows why an
entry matched. A typing error still finds something.

## Motivation

Recordings often have names like `REC00417.cfg`. What people know is the
substation, the line or the day. The picker already reads every `.cfg` and
shows the station, but typing its name finds nothing. `list --station` does,
but it can't open the recording in the viewer.

## Scope

In: the search text of the file picker, its ranking and display.
Out: the contents of `.dat` files, an index on disk, a query language with OR
and NOT, ranges of dates (`list --since` has them), new options of `list`.

## Guide-level explanation

Type what you know, in any order:

| Typed | Finds |
|-------|-------|
| `substation b` | station `SUBSTATION B`, or a file `substation_b_01.cfg` |
| `line4 2026-10` | recordings of circuit `LINE 4` from October 2026 |
| `relay 21 trip` | device `RELAY 21` with a channel `TRIP_A` |
| `station:north` | `north` in the station name only |
| `"line 4"` | exactly these words in this order |
| `sustation` | nothing has this name: shows `SUBSTATION B` as similar |
| `/^a.*\.cfg` | regular expression on the path, as today |

```
┌ Open recording · with subdirectories · /archive ─────────────────────────┐
│› line4 2026-10▏                                                          │
│                                                                          │
│  2026/REC00417.cfg        SUBSTATION B    2026-10-20 14:00:00    8A 10D  │
│  2026/REC00421.cfg        SUBSTATION B    2026-10-22 09:13:41    8A 10D  │
│                                                                          │
│1 / 2 · 512 entries · circuit: LINE 4                                     │
└──────────────────────────────────────────────────────────────────────────┘
```

Matched text in the rows is highlighted. The bottom line names what matched
where the row doesn't show it.

## Reference-level explanation

### Query

- **Words** are separated by spaces. All must match, each in any field.
  `"…"` makes one word of several; a missing closing quote is fine while
  typing.
- **Field prefix:** `name:`, `station:`, `device:`, `date:`, `circuit:` or
  `channel:` before a word (or quoted words) searches only there. Any other
  prefix is plain text. A prefix without a word is ignored.
- **`/` at the start:** a regular expression on the path, unchanged.
- An empty query shows all entries in scan order, as today.

### Fields

| Field | From |
|-------|------|
| `name` | path relative to the picker's directory |
| `station`, `device` | `station_name`, `device_id` |
| `date` | start time as shown, `2026-10-20 14:00:00` |
| `circuit` | `circuit` of the analog and binary channels |
| `channel` | `id` of the analog and binary channels |

Directories and recordings whose `.cfg` can't be read have only `name`.

### Comparing

Query and fields are brought to the same form, then a word matches if the
field contains it **(proposal)**:

- lower case; `ä ö ü ß` become `ae oe ue ss`;
- `_ - . / \ :` and spaces become one space;
- a space goes between a letter and a digit, so `line4` equals `LINE 4`.

### Order

Directories stay first. Recordings are ranked by their worst word, the same
rank in scan order **(proposal)**:

1. at the start of a word in `name`, `station` or `device`
2. elsewhere in these, or in `date`
3. in `circuit` or `channel`

Results still arrive while the scan runs, and a better one may move in above.
The selection stays on its entry; until the user moves it, it stays on the
first row.

### Similar names

Only when no entry matches: words of 5 letters or more may differ by one
letter (wrong, missing, extra, or two swapped) from a word of `name`,
`station`, `device` or `circuit`. Other words must match as usual. The bottom
line then says `no exact match · 3 similar`. The first exact match replaces
them. **(proposal)**

### Display

- Matched text is highlighted in the path, station and start time with a
  theme role; bold too, so it is visible without colors. Text that only
  matches after the conversion above is highlighted as a whole column.
- The bottom line adds `device: …`, `circuit: …` or `channel: …` for the
  selected entry when that is where a word matched.

### Speed

The scan parses each `.cfg` already; it keeps the converted fields with the
entry, each channel and circuit name once. No file is read while typing.
Goal: under 50 ms per key with 10 000 recordings. A new entry is compared
alone, as today.

## Dependencies

None. Comparing and the one-letter rule are short enough to write; a fuzzy
search crate matches scattered letters, which suits file names but finds too
much in channel lists.

## Testing

- Core, without a terminal: words, quotes, prefixes, conversion, each field,
  ranks, similar names, selection while entries arrive.
- TUI render tests: highlight, bottom line, `--no-color`.
- Speed: 10 000 generated entries, measured once and noted in step 1.

## Implementation plan

1. **Search in the configuration**
   - Status: done
   - Files: core `view/picker.rs`, new `view/query.rs`; `widgets/filepicker.rs`
   - Result: words, prefixes and all fields are found; 10 000 recordings with 122
     channels take 1 to 5 ms per key (release build)
   - Tests: query and fields in core; the existing picker tests
2. **Ranking and display**
   - Status: done
   - Files: core `view/`; `tui/app.rs`, `widgets/filepicker.rs`, `theme.rs`
   - Result: best first, stable selection, highlight, reason in the bottom line
   - Tests: ranks and selection in core; render tests
3. **Similar names**
   - Status: todo
   - Files: core `view/query.rs`; `widgets/filepicker.rs`
   - Result: a typing error still finds the station
   - Tests: the one-letter rule; exact matches replace similar ones

Each step updates `spec.md` and `docs/src/viewer/file-picker.md`.

## Open questions

1. **Order:** best match first, or always in scan order? Proposed: best first.
   Scan order is calmer, but the match you want can be far down.
2. **Similar names:** build step 3? Proposed: yes. Without it, a typing error
   shows an empty list.
