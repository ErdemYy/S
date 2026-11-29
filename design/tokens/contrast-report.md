# S — Kontrast raporu (GENERATED)

`node design/tokens/build.mjs` tarafından `tokens.json`'dan üretilir. WCAG 2.x göreli parlaklık formülü; yarı saydam renkler `bg-primary` üzerine kompozitlenerek ölçülür. Eşik: metin 4.5:1 (AA normal), metin dışı 3:1 (WCAG 1.4.11).

## Koyu tema

| Ön plan | Arka plan | Oran | Eşik | Sonuç | Kullanım |
|---|---|---|---|---|---|
| `text-primary` #F5F5F7 | `bg-primary` #080809 | 18.39 | 4.5 | PASS | Body text |
| `text-primary` #F5F5F7 | `surface-elevated` #151517 | 16.75 | 4.5 | PASS | Body text on panels |
| `text-primary` #F5F5F7 | `surface-translucent` #121213 | 17.24 | 4.5 | PASS | Text on floating glass (composited over bg-primary) |
| `text-secondary` #A1A1AA | `bg-primary` #080809 | 7.81 | 4.5 | PASS | Secondary text |
| `text-secondary` #A1A1AA | `surface-elevated` #151517 | 7.12 | 4.5 | PASS | Secondary text on panels |
| `text-secondary` #A1A1AA | `surface-raised` #1C1C1F | 6.63 | 4.5 | PASS | Secondary text on raised controls |
| `text-secondary` #A1A1AA | `surface-translucent` #121213 | 7.32 | 4.5 | PASS | Secondary text on floating glass |
| `text-muted` #85858E | `bg-primary` #080809 | 5.47 | 4.5 | PASS | Muted/caption text |
| `text-muted` #85858E | `bg-secondary` #0E0E10 | 5.27 | 4.5 | PASS | Muted text on secondary bg |
| `text-muted` #85858E | `surface-elevated` #151517 | 4.99 | 4.5 | PASS | Muted text on panels |
| `text-muted` #85858E | `surface-raised` #1C1C1F | 4.65 | 4.5 | PASS | Muted text on raised controls |
| `accent-text` #FF6A3D | `bg-primary` #080809 | 7.04 | 4.5 | PASS | Accent text / links |
| `accent-text` #FF6A3D | `surface-elevated` #151517 | 6.41 | 4.5 | PASS | Accent text on panels |
| `text-on-accent` #080809 | `accent` #FF6A3D | 7.04 | 4.5 | PASS | Label on accent fill (primary action) |
| `focus-ring` #FF6A3D | `bg-primary` #080809 | 7.04 | 3 | PASS | Focus ring (non-text, WCAG 1.4.11) |
| `focus-ring` #FF6A3D | `surface-elevated` #151517 | 6.41 | 3 | PASS | Focus ring on panels |
| `selection-indicator` #FF6A3D | `surface-elevated` #151517 | 6.41 | 3 | PASS | Selection indicator (non-text) |
| `success` #3DD68C | `bg-primary` #080809 | 10.67 | 4.5 | PASS | Success text/icon |
| `success` #3DD68C | `surface-elevated` #151517 | 9.72 | 4.5 | PASS | Success on panels |
| `warning` #F2B640 | `bg-primary` #080809 | 11.00 | 4.5 | PASS | Warning text/icon |
| `warning` #F2B640 | `surface-elevated` #151517 | 10.02 | 4.5 | PASS | Warning on panels |
| `error` #FF5A72 | `bg-primary` #080809 | 6.63 | 4.5 | PASS | Error text/icon |
| `error` #FF5A72 | `surface-elevated` #151517 | 6.04 | 4.5 | PASS | Error on panels |
| `info` #8FB3FF | `bg-primary` #080809 | 9.59 | 4.5 | PASS | Info text/icon |
| `info` #8FB3FF | `surface-elevated` #151517 | 8.74 | 4.5 | PASS | Info on panels |
| `border-strong` #36363B | `bg-primary` #080809 | 1.67 | 1.5 | PASS | Control boundary (informational; meaningful boundaries need 3:1 via focus/indicator) |

## Açık tema

| Ön plan | Arka plan | Oran | Eşik | Sonuç | Kullanım |
|---|---|---|---|---|---|
| `text-primary` #080809 | `bg-primary` #F5F5F7 | 18.39 | 4.5 | PASS | Body text |
| `text-primary` #080809 | `surface-elevated` #FFFFFF | 20.02 | 4.5 | PASS | Body text on panels |
| `text-primary` #080809 | `surface-translucent` #FDFDFD | 19.62 | 4.5 | PASS | Text on floating glass (composited over bg-primary) |
| `text-secondary` #4F4F57 | `bg-primary` #F5F5F7 | 7.45 | 4.5 | PASS | Secondary text |
| `text-secondary` #4F4F57 | `surface-elevated` #FFFFFF | 8.11 | 4.5 | PASS | Secondary text on panels |
| `text-secondary` #4F4F57 | `surface-raised` #FAFAFB | 7.78 | 4.5 | PASS | Secondary text on raised controls |
| `text-secondary` #4F4F57 | `surface-translucent` #FDFDFD | 7.95 | 4.5 | PASS | Secondary text on floating glass |
| `text-muted` #64646C | `bg-primary` #F5F5F7 | 5.39 | 4.5 | PASS | Muted/caption text |
| `text-muted` #64646C | `bg-secondary` #EDEDF0 | 5.02 | 4.5 | PASS | Muted text on secondary bg |
| `text-muted` #64646C | `surface-elevated` #FFFFFF | 5.86 | 4.5 | PASS | Muted text on panels |
| `text-muted` #64646C | `surface-raised` #FAFAFB | 5.62 | 4.5 | PASS | Muted text on raised controls |
| `accent-text` #B53C0F | `bg-primary` #F5F5F7 | 5.33 | 4.5 | PASS | Accent text / links |
| `accent-text` #B53C0F | `surface-elevated` #FFFFFF | 5.80 | 4.5 | PASS | Accent text on panels |
| `text-on-accent` #080809 | `accent` #FF6A3D | 7.04 | 4.5 | PASS | Label on accent fill (primary action) |
| `focus-ring` #E0501F | `bg-primary` #F5F5F7 | 3.61 | 3 | PASS | Focus ring (non-text, WCAG 1.4.11) |
| `focus-ring` #E0501F | `surface-elevated` #FFFFFF | 3.94 | 3 | PASS | Focus ring on panels |
| `selection-indicator` #E0501F | `surface-elevated` #FFFFFF | 3.94 | 3 | PASS | Selection indicator (non-text) |
| `success` #0B7442 | `bg-primary` #F5F5F7 | 5.37 | 4.5 | PASS | Success text/icon |
| `success` #0B7442 | `surface-elevated` #FFFFFF | 5.85 | 4.5 | PASS | Success on panels |
| `warning` #875400 | `bg-primary` #F5F5F7 | 5.85 | 4.5 | PASS | Warning text/icon |
| `warning` #875400 | `surface-elevated` #FFFFFF | 6.37 | 4.5 | PASS | Warning on panels |
| `error` #C01B3C | `bg-primary` #F5F5F7 | 5.57 | 4.5 | PASS | Error text/icon |
| `error` #C01B3C | `surface-elevated` #FFFFFF | 6.06 | 4.5 | PASS | Error on panels |
| `info` #2B57CC | `bg-primary` #F5F5F7 | 5.78 | 4.5 | PASS | Info text/icon |
| `info` #2B57CC | `surface-elevated` #FFFFFF | 6.29 | 4.5 | PASS | Info on panels |
| `border-strong` #B9B9C1 | `bg-primary` #F5F5F7 | 1.79 | 1.5 | PASS | Control boundary (informational; meaningful boundaries need 3:1 via focus/indicator) |

## Yasaklı kombinasyonlar (kasıtlı olarak kullanılmaz)

| Ön plan | Arka plan | Oran | Neden |
|---|---|---|---|
| #FF6A3D | #F5F5F7 | 2.61 | Signal Orange as text on Pearl fails AA — use accent-text (signal-700) in light theme |
| #FFFFFF | #FF6A3D | 2.85 | White label on Signal Orange fails AA — use text-on-accent (Void) |
| #A1A1AA | #F5F5F7 | 2.35 | Titanium as text on Pearl fails AA — light theme uses ink-600/ink-500 |

## Spring easing (simüle edilmiş)

| Token | stiffness / damping | Yerleşme süresi | Aşma (overshoot) |
|---|---|---|---|
| `--s-spring-snappy` | 1100 / 60 | 213 ms | 0.0% |
| `--s-spring-smooth` | 620 / 44 | 258 ms | 0.1% |
| `--s-spring-gentle` | 420 / 36 | 303 ms | 0.1% |

Toplam başarısız kontrol: **0**
