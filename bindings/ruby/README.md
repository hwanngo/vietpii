# vietpii (Ruby)

Detect and redact personal data (PII) in Vietnamese text, from Ruby.

Phát hiện và che dữ liệu cá nhân trong văn bản tiếng Việt.

Ruby bindings over the Rust core through its C ABI. The default engine
**loads no model and reads no file** — it recognises 19 entity kinds,
17 of them redacted by default, using rules alone.

## Install

```bash
gem install vietpii --pre
```

`--pre` is needed while the only published versions are prereleases: RubyGems
leaves those out of the default resolution.

Prebuilt gems ship for five platforms — Linux and macOS on both x86-64 and
arm64, plus Windows x64 — each embedding its own native library. On anything
else `gem install` gets the plain gem, which embeds none, and you point
`VIETPII_LIBRARY` at a build of your own. See
[Finding the native library](#finding-the-native-library).

## Use

```ruby
require "vietpii"

engine = Vietpii::Engine.new
engine.analyze("Nguyễn Thị Hà, SĐT 0912345678, CCCD 001199012345")
```

```
PERSON       byte  0..18  char  0..13  score 0.67  "Nguyễn Thị Hà"
PHONE        byte 25..35  char 19..29  score 1.00  "0912345678"
NATIONAL_ID  byte 42..54  char 36..48  score 0.95  "001199012345"
```

## Offsets: Ruby gets both, and they are not interchangeable

This is the single easiest thing to get wrong. Vietnamese text is multi-byte, so
a character offset and a byte offset are different numbers for the same position.

`start`/`finish` are **byte** offsets, which is what the Rust core works in.
Use them with `String#byteslice`:

```ruby
f = engine.analyze(text).first
text.byteslice(f.start, f.finish - f.start)
# => "Nguyễn Thị Hà"        ✅
```

`String#[]` counts **characters**, so feeding it byte offsets reads past the end:

```ruby
text[f.start...f.finish]
# => "Nguyễn Thị Hà, SĐT"   ❌ eighteen characters, not eighteen bytes
```

For `[]`, use the character offsets, which this binding computes for you:

```ruby
text[f.char_start...f.char_finish]
# => "Nguyễn Thị Hà"        ✅
```

Ruby is luckier than JavaScript here: `byteslice` means the core's native byte
offsets are usable directly, with no conversion step.

## Entities

```ruby
Vietpii.entities.size                                  # => 19
Vietpii.entities.count { |_, v| v.default }            # => 17
Vietpii.entities["PHONE"].sensitivity                  # => "basic"
Vietpii.entities["PHONE"].default                      # => true
```

Entity `description` comes from the Rust core and is written in Vietnamese.

## Finding the native library

The gem looks in three places, in order:

1. `ENV["VIETPII_LIBRARY"]` — an explicit path, for development or an unusual install.
2. `vendor/` inside the gem — where a released gem carries the library for each platform.
3. The system library path.

If none of them has it, loading raises `Vietpii::LibraryNotFound` with the list
of paths it tried.

## The ABI guard

The native library reports the size and offset of every struct it exposes
(`vietpii_abi_info`). This binding checks those against its own declarations
**when the library loads**, and raises `Vietpii::AbiMismatch` naming the exact
field if they disagree:

```
layout struct lệch giữa gem và thư viện native —
  size_finding: gem nghĩ 120, thư viện nói 112;
  offset_finding_score: gem nghĩ 112, thư viện nói 104
```

A gem paired with a mismatched library fails loudly at load instead of quietly
reading garbage out of the wrong bytes. `test_abi_layout_agrees_with_the_library`
keeps the check honest, so it cannot rot into comparing nothing.

## Threads

An `Engine` is safe to share across threads — the Rust core takes `&self` and
holds no mutable state. `analyze` copies every result into Ruby objects and frees
the native buffer before returning, so no Rust memory outlives the call.

## Redacting

```ruby
r = engine.redact("Nguyễn Thị Hà, SĐT 0912345678")
r.text              # => "<PERSON_1>, SĐT <PHONE_1>"
r.restore           # => "Nguyễn Thị Hà, SĐT 0912345678"
```

`pseudonymize` is the default: each value gets a stable alias, so a model can
still tell two people apart, and `restore_in` puts the real values back on your
side once it answers.

```ruby
r.restore_in("Đã ghi nhận <PERSON_1> với số <PHONE_1>.")
# => "Đã ghi nhận Nguyễn Thị Hà với số 0912345678."

r.restore_in("")      # => "" — không phải văn bản gốc. Xem bên dưới.
# => "Đã ghi nhận Nguyễn Thị Hà với số 0912345678."
```

Five operators: `Operator.label`, `.remove`, `.mask(keep_last:, char:)`,
`.hash(key:, length:)` and `.pseudonymize(key:)`. `hash` gives the same tag for
the same value in **every** text sharing a key, which is what makes anonymised
records comparable across files.

### Neither reversibility flag means what it sounds like

This is the one place where a plausible reading is wrong, so check
`restores_exactly?` rather than either flag alone.

`fully_reversible?` only says every mapping entry is marked restorable. Under
`label`, two different numbers both become `<PHONE>`, so restore puts the first
one in both places and silently loses the second:

```ruby
r = engine.redact("Gọi 0912345678 hoặc 0987654321", Vietpii::Operator.label)
r.fully_reversible?   # => true
r.byte_exact?         # => false
r.restore             # => "Gọi 0912345678 hoặc 0912345678"   ❌
```

`byte_exact?` has the mirror-image problem. The core only examines entries that
are restorable, so when none of them is — `remove`, `mask` — the check passes
over an empty set and reports `true` for a redaction that recovers nothing:

```ruby
r = engine.redact(text, Vietpii::Operator.remove)
r.byte_exact?         # => true, vacuously
r.fully_reversible?   # => false
r.restores_exactly?   # => false
```

Both tests are pinned in `test_vietpii.rb` with the wrong-looking results spelled
out, so the behaviour cannot drift unnoticed.

### `restore_in("")` returns `""`, not the original

The C ABI underneath reads a length of 0 as "restore the redacted text itself",
which saves it a function. Passed straight through, that turns the LLM round
trip into a disclosure: an empty model reply handed to `restore_in` would come
back as the **whole original text, personal data included**, exactly where the
caller expected an empty string.

So the binding stops it, and restoring into an empty string gives an empty
string. `restore` is where the sentinel lives, because restoring the redacted
text is the only thing that method does.

```ruby
r.restore_in("")      # => ""
r.restore             # => "Nguyễn Thị Hà, SĐT 0912345678"
```

Go, Java and .NET guard it the same way. Ruby was the last one to, in
`0.1.0-rc.4`; `0.1.0-rc.3` shipped to RubyGems without the guard.

## Licence

MIT OR Apache-2.0, matching the core.
