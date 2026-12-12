# vietpii (Ruby)

Detect and redact personal data (PII) in Vietnamese text, from Ruby.

Phát hiện và che dữ liệu cá nhân trong văn bản tiếng Việt.

Ruby bindings over the Rust core through its C ABI. The default engine
**loads no model and reads no file** — it recognises 19 entity kinds,
17 of them redacted by default, using rules alone.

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

## Not here yet

`redact` and the restore mapping are not exposed yet; this first cut covers
detection. The 27-function C ABI has them, so they are a wiring job, not a
design question.

## Licence

MIT OR Apache-2.0, matching the core.
