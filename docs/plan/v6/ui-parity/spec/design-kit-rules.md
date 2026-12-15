# Design kit rules (verbatim CSS), the written spec for steps K-1..K-6

Source: `docs/design/v2/sharex-design.html`, `<style>` block lines 9-585. Every value below is copied, not measured; `L<n>` is the line in that file.
Tokens (px): `--sx-h-sm` 28, `--sx-h-md` 34, `--sx-h-lg` 40, radius xs 3 / sm 6 / md 8 / lg 12 / xl 16, tile 44, toolbar button 36,
nav item 36, settings nav 240, sidebar 282, icon xs 12 / sm 14 / md 16 / lg 18 / xl 20 / xxl 24, icon stroke 1.75; text sizes:
caption 11/14 w500, small 12/16, body 13/18, label 13/18 w500, body-lg 14/20, heading 15/20 w600, title 18/24 w600, headline 22/28 w600; mono 12/18.
Colours dark: app #131417, panel #191A1E, card #1F2025, toolbar #16171A, elevated #26272D, inset #101114, control #24252B (hover #2D2E35,
pressed #363740, border #34353D), border #2A2B32, text #ECEDF0 / secondary #A7AAB3 / tertiary #7A7D88 / disabled #575A64, accent #09AAFF.
The Rust kit already has these tokens (`crates/ui-kit/src/theme/generated.rs`, test `theme/tests.rs`); what is missing is composing them as below.

## Dialog frame (K-1)

- L240: `.tile { width: var(--sx-tile); height: var(--sx-tile); border-radius: var(--sx-radius-md); display: grid; place-items: center; background: var(--sx-accent-subtle); color: var(--sx-accent); flex: none; }`
- L241: `.tile .ic { font-size: 22px; }`
- L242: `.tile.success { background: color-mix(in srgb, var(--sx-color-success) 15%, transparent); color: var(--sx-color-success); }`
- L243: `.tile.warning { background: color-mix(in srgb, var(--sx-color-warning) 16%, transparent); color: var(--sx-color-warning); }`
- L244: `.tile.error { background: color-mix(in srgb, var(--sx-color-error) 15%, transparent); color: var(--sx-color-error); }`
- L245: `.tile.sm { width: 32px; height: 32px; border-radius: var(--sx-radius-sm); } .tile.sm .ic { font-size: 16px; }`
- L246: `.tile.solid { background: var(--sx-accent-gradient); color: var(--sx-accent-fg); }`
- L366: `.tile.neutral { background: var(--sx-color-control-pressed); color: var(--sx-color-text-secondary); }`
- L455: `.dlg-head { display: flex; align-items: center; gap: 14px; padding: 18px 20px 6px; } .dlg-head .t { font-size: 18px; font-weight: 600; line-height: 24px; letter-spacing: -.01em; } .dlg-head .s { color: var(--sx-color-text-secondary); font-size: 13px; margin-top: 2px; }`
- L456: `.dlg-body { padding: 12px 20px 16px; display: flex; flex-direction: column; gap: 14px; min-height: 0; flex: 1; }`
- L457: `.dlg-foot { display: flex; gap: 8px; justify-content: flex-end; padding: 12px 20px; border-top: 1px solid var(--sx-color-border); background: var(--sx-color-bg-panel); }`
- L458: `.dlg-foot .left { margin-right: auto; display: flex; gap: 8px; align-items: center; }`
- L459: `.stage { position: relative; overflow: hidden; }`
- L460: `.scrim { position: absolute; inset: 0; background: var(--sx-color-scrim); display: grid; place-items: center; padding: 20px; z-index: 20; }`
- L461: `.overlay-card { background: var(--sx-color-bg-elevated); border: 1px solid var(--sx-color-border-strong); border-radius: var(--sx-radius-lg); box-shadow: var(--sx-shadow-lg); width: min(560px, 100%); max-height: 100%; display: flex; flex-direction: column; overflow: hidden; }`
- L462: `.overlay-card .dlg-body { overflow: auto; }`

## Buttons (K-2)

- L267: `.btn { display: inline-flex; align-items: center; justify-content: center; gap: 8px; height: var(--sx-h-md); padding: 0 14px; flex: none; border: 1px solid var(--sx-color-control-border); border-radius: var(--sx-radius-sm); background: var(--sx-color-control-bg); color: var(--sx-color-text); font: 500 13px/1 var(--sx-font-sans); cursor: pointer; white-space: nowrap; transition: background var(--sx-duration-fast) var(--sx-ease-standard), border-color var(--sx-duration-fast), box-shadow var(--sx-duration-fast); }`
- L272: `.btn:hover, .btn.hover { background: var(--sx-color-control-hover); border-color: var(--sx-color-control-border-hover); }`
- L273: `.btn:active, .btn.pressed { background: var(--sx-color-control-pressed); }`
- L274: `.btn:focus-visible, .btn.focus { outline: none; box-shadow: var(--sx-focus-ring); }`
- L275: `.btn.primary, .btn.active { background: var(--sx-accent-gradient); border-color: transparent; color: var(--sx-accent-fg); }`
- L276: `.btn.primary:hover, .btn.active:hover, .btn.primary.hover { background: var(--sx-accent-hover); border-color: transparent; }`
- L277: `.btn.primary:active { background: var(--sx-accent-pressed); }`
- L278: `.btn.ghost { background: transparent; border-color: transparent; }`
- L279: `.btn.ghost:hover { background: var(--sx-color-control-hover); }`
- L280: `.btn.subtle { background: var(--sx-accent-subtle); border-color: transparent; color: var(--sx-accent); }`
- L281: `.btn.subtle:hover { background: var(--sx-accent-subtle-hover); }`
- L282: `.btn.danger { background: color-mix(in srgb, var(--sx-color-error) 14%, transparent); border-color: color-mix(in srgb, var(--sx-color-error) 45%, transparent); color: var(--sx-color-error); }`
- L283: `.btn.danger:hover { background: color-mix(in srgb, var(--sx-color-error) 24%, transparent); }`
- L284: `.btn.danger.solid { background: var(--sx-color-task-cancel); border-color: transparent; color: #fff; }`
- L285: `.btn.success.solid { background: var(--sx-color-task-continue); border-color: transparent; color: #fff; }`
- L286: `.btn.task-cancel { background: var(--sx-color-task-cancel); border-color: transparent; color: #fff; }`
- L287: `.btn.task-cancel:hover { background: #EF4444; }`
- L288: `.btn.task-continue { background: var(--sx-color-task-continue); border-color: transparent; color: #fff; }`
- L289: `.btn.task-continue:hover { background: #13DD9A; }`
- L290: `.btn.sm { height: var(--sx-h-sm); padding: 0 10px; font-size: 12px; gap: 6px; } .btn.lg { height: var(--sx-h-lg); padding: 0 18px; font-size: 14px; }`
- L291: `.btn.icon { width: var(--sx-h-md); padding: 0; } .btn.icon.sm { width: var(--sx-h-sm); } .btn.icon.lg { width: var(--sx-h-lg); }`
- L292: `.btn.block { width: 100%; }`
- L293: `.btn[disabled], .btn.disabled { opacity: .4; pointer-events: none; }`
- L294: `.btn .kbd { margin-left: 4px; }`
- L295: `.btn.tool { width: var(--sx-toolbar-button); height: var(--sx-toolbar-button); padding: 0; background: transparent; border-color: transparent; color: var(--sx-color-text-secondary); border-radius: var(--sx-radius-sm); }`
- L296: `.btn.tool .ic { font-size: 18px; }`
- L297: `.btn.tool:hover { background: var(--sx-color-control-hover); color: var(--sx-color-text); }`
- L298: `.btn.tool.active { background: var(--sx-accent-subtle); color: var(--sx-accent); border-color: transparent; }`
- L299: `.btn.tool.active:hover { background: var(--sx-accent-subtle-hover); }`
- L300: `.btn.big { height: auto; padding: 14px 16px; justify-content: flex-start; text-align: left; gap: 14px; white-space: normal; }`
- L301: `.btn.big .t { font-weight: 600; font-size: 14px; } .btn.big .s { font-weight: 400; font-size: 12px; color: var(--sx-color-text-secondary); margin-top: 3px; }`
- L302: `.btn.split { padding-right: 0; gap: 0; } .btn.split .chev { margin-left: 8px; padding: 0 8px; align-self: stretch; display: grid; place-items: center; border-left: 1px solid var(--sx-color-control-border); }`
- L303: `.btn-group { display: inline-flex; } .btn-group .btn { border-radius: 0; margin-left: -1px; } .btn-group .btn:first-child { border-radius: var(--sx-radius-sm) 0 0 var(--sx-radius-sm); margin: 0; } .btn-group .btn:last-child { border-radius: 0 var(--sx-radius-sm) var(--sx-radius-sm) 0; }`
- L368: `.btn.refreshing .ic { animation: spin .8s linear infinite; }`
- L370: `.kbd { display: inline-flex; align-items: center; height: 20px; padding: 0 6px; border-radius: 4px; border: 1px solid var(--sx-color-control-border); border-bottom-width: 2px; background: var(--sx-color-control-bg); font: 500 11px/1 var(--sx-font-sans); color: var(--sx-color-text-secondary); }`
- L511: `.btn.primary .tile, .btn.big.primary .tile { background: rgba(255,255,255,.22); color: inherit; } .btn.big.primary .s { color: inherit; opacity: .8; }`

## Fields and forms (K-3)

- L306: `.input, .select, .num, .textarea { display: flex; align-items: center; gap: 6px; min-height: var(--sx-h-md); padding: 0 10px; width: 100%; min-width: 0; background: var(--sx-color-control-bg); border: 1px solid var(--sx-color-control-border); border-radius: var(--sx-radius-sm); color: var(--sx-color-text); font: 400 13px/18px var(--sx-font-sans); transition: border-color var(--sx-duration-fast), box-shadow var(--sx-duration-fast), background var(--sx-duration-fast); }`
- L311: `.input:hover, .select:hover, .num:hover, .textarea:hover { border-color: var(--sx-color-control-border-hover); }`
- L312: `.input.focus, .select.focus, .num.focus, .textarea.focus { border-color: var(--sx-accent); box-shadow: 0 0 0 3px var(--sx-accent-subtle); }`
- L313: `.input .ph, .textarea .ph, .select .ph { color: var(--sx-color-text-tertiary); }`
- L314: `.input .v-, .input .val { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }`
- L315: `.input.mono, .textarea.mono { font-family: var(--sx-font-mono); font-size: 12px; }`
- L316: `.input .suffix, .num .suffix { color: var(--sx-color-text-tertiary); font-size: 12px; }`
- L317: `.select { cursor: pointer; justify-content: space-between; } .select .val { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; } .select > .ic:last-child { color: var(--sx-color-text-tertiary); font-size: 14px; }`
- L318: `.num { padding-right: 0; } .num .val { flex: 1; } .num .spin { display: flex; flex-direction: column; align-self: stretch; border-left: 1px solid var(--sx-color-control-border); width: 22px; } .num .spin span { flex: 1; display: grid; place-items: center; color: var(--sx-color-text-tertiary); } .num .spin span + span { border-top: 1px solid var(--sx-color-control-border); } .num .spin .ic { font-size: 10px; }`
- L319: `.textarea { align-items: flex-start; padding: 8px 10px; min-height: 80px; white-space: pre-wrap; overflow: hidden; }`
- L320: `.input.disabled, .select.disabled, .num.disabled, .textarea.disabled, .input[disabled] { background: var(--sx-color-control-disabled); color: var(--sx-color-text-disabled); pointer-events: none; }`
- L321: `.input.error, .textarea.error { border-color: var(--sx-color-error); box-shadow: 0 0 0 3px color-mix(in srgb, var(--sx-color-error) 18%, transparent); }`
- L322: `.input.success { border-color: var(--sx-color-success); }`
- L323: `.input.ro { background: var(--sx-color-bg-inset); }`
- L324: `.input.w-xs, .select.w-xs, .num.w-xs { width: 72px; } .w-sm { width: 110px; } .w-md { width: 170px; } .w-lg { width: 260px; } .w-xl { width: 360px; } .input.search { padding-left: 10px; } .select.fit, .input.fit, .num.fit { width: auto; }`
- L326: `.check, .radio, .switch-row { display: inline-flex; align-items: flex-start; gap: 10px; font-weight: 400; cursor: pointer; line-height: 18px; }`
- L327: `.check .box, .radio .box { width: 16px; height: 16px; flex: none; margin-top: 1px; border: 1.5px solid var(--sx-color-control-border-hover); border-radius: 4px; display: grid; place-items: center; background: var(--sx-color-control-bg); color: transparent; transition: all var(--sx-duration-fast); }`
- L328: `.check .box .ic { font-size: 12px; stroke-width: 3; }`
- L329: `.check.on .box { background: var(--sx-accent-gradient); border-color: transparent; color: var(--sx-accent-fg); }`
- L330: `.check.mixed .box { background: var(--sx-accent-gradient); border-color: transparent; color: var(--sx-accent-fg); }`
- L331: `.radio .box { border-radius: 50%; } .radio.on .box { border-color: var(--sx-accent); background: var(--sx-color-control-bg); } .radio.on .box::after { content: ""; width: 8px; height: 8px; border-radius: 50%; background: var(--sx-accent); }`
- L332: `.check.disabled, .radio.disabled, .switch-row.disabled { opacity: .4; pointer-events: none; }`
- L333: `.check .d, .radio .d { color: var(--sx-color-text-secondary); font-size: 12px; margin-top: 2px; }`
- L334: `.switch { width: 34px; height: 20px; border-radius: 999px; background: var(--sx-color-control-pressed); border: 1px solid var(--sx-color-control-border); position: relative; flex: none; transition: all var(--sx-duration-base) var(--sx-ease-standard); }`
- L335: `.switch::after { content: ""; position: absolute; top: 2px; left: 2px; width: 14px; height: 14px; border-radius: 50%; background: var(--sx-color-text-secondary); transition: all var(--sx-duration-base) var(--sx-ease-standard); }`
- L336: `.switch.on { background: var(--sx-accent-gradient); border-color: transparent; } .switch.on::after { left: 16px; background: var(--sx-accent-fg); }`
- L337: `.switch-row { width: 100%; align-items: center; justify-content: space-between; padding: 8px 12px; border-radius: var(--sx-radius-sm); background: var(--sx-color-control-bg); border: 1px solid var(--sx-color-border); }`
- L338: `.switch-row:hover { background: var(--sx-color-control-hover); }`
- L339: `.slider { display: flex; align-items: center; gap: 10px; width: 100%; }`
- L340: `.slider .track { position: relative; height: 4px; border-radius: 2px; background: var(--sx-color-control-pressed); flex: 1; }`
- L341: `.slider .track i { position: absolute; left: 0; top: 0; bottom: 0; background: var(--sx-accent-gradient); border-radius: 2px; }`
- L342: `.slider .track b { position: absolute; top: 50%; width: 14px; height: 14px; border-radius: 50%; background: #fff; border: 2px solid var(--sx-accent); transform: translate(-50%, -50%); box-shadow: var(--sx-shadow-xs); }`
- L343: `.slider .out { min-width: 36px; text-align: right; font-variant-numeric: tabular-nums; color: var(--sx-color-text-secondary); font-size: 12px; }`
- L377: `.field { display: flex; flex-direction: column; gap: 6px; min-width: 0; }`
- L378: `.field > label, .lbl { font-weight: 500; color: var(--sx-color-text); font-size: 13px; }`
- L379: `.field .hint, .hint { color: var(--sx-color-text-tertiary); font-size: 12px; line-height: 16px; }`
- L380: `.field .err, .err { color: var(--sx-color-error); font-size: 12px; display: flex; gap: 6px; align-items: center; }`
- L381: `.swatch { width: 22px; height: 22px; border-radius: 5px; border: 1px solid var(--sx-color-control-border-hover); flex: none; background-image: linear-gradient(var(--c, transparent), var(--c, transparent)), conic-gradient(var(--sx-color-checker-b) 25%, var(--sx-color-checker-a) 0 50%, var(--sx-color-checker-b) 0 75%, var(--sx-color-checker-a) 0); background-size: 100% 100%, 8px 8px; }`
- L382: `.picker { display: inline-flex; align-items: center; gap: 8px; height: var(--sx-h-md); padding: 0 8px 0 6px; border: 1px solid var(--sx-color-control-border); border-radius: var(--sx-radius-sm); background: var(--sx-color-control-bg); cursor: pointer; font-weight: 500; }`
- L383: `.picker:hover { background: var(--sx-color-control-hover); } .picker.active { background: var(--sx-accent-subtle); border-color: var(--sx-accent-border); color: var(--sx-accent); }`
- L384: `.picker > .ic:last-child { color: var(--sx-color-text-tertiary); font-size: 12px; }`
- L504: `.dashed { border: 1.5px dashed var(--sx-color-control-border-hover); border-radius: var(--sx-radius-md); background: transparent; }`
- L505: `.dropzone { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 6px; text-align: center; padding: 24px; color: var(--sx-color-text-secondary); } .dropzone .ic { font-size: 28px; color: var(--sx-color-text-tertiary); }`
- L506: `.mono-box { background: var(--sx-color-bg-inset); border: 1px solid var(--sx-color-border); border-radius: var(--sx-radius-sm); padding: 10px 12px; font: 12px/18px var(--sx-font-mono); color: var(--sx-color-text-secondary); white-space: pre-wrap; overflow: hidden; }`

## Cards, segmented, tabs, badges (K-4)

- L263: `.sep { height: 1px; background: var(--sx-color-separator); border: 0; margin: 4px 0; align-self: stretch; }`
- L264: `.vsep { width: 1px; align-self: stretch; background: var(--sx-color-separator); margin: 0 4px; }`
- L344: `.seg { display: inline-flex; padding: 2px; gap: 2px; border-radius: var(--sx-radius-sm); background: var(--sx-color-bg-inset); border: 1px solid var(--sx-color-border); }`
- L345: `.seg > span { display: inline-flex; align-items: center; gap: 6px; height: 28px; padding: 0 12px; border-radius: 4px; font-weight: 500; color: var(--sx-color-text-secondary); cursor: pointer; white-space: nowrap; }`
- L346: `.seg > span:hover { color: var(--sx-color-text); } .seg > span.on { background: var(--sx-color-bg-elevated); color: var(--sx-color-text); box-shadow: var(--sx-shadow-xs); }`
- L347: `.seg.accent > span.on { background: var(--sx-accent-gradient); color: var(--sx-accent-fg); }`
- L348: `.seg.full { display: flex; } .seg.full > span { flex: 1; justify-content: center; }`
- L349: `.tabs { display: flex; gap: 4px; border-bottom: 1px solid var(--sx-color-border); }`
- L350: `.tabs > span { display: inline-flex; align-items: center; gap: 6px; padding: 8px 12px; margin-bottom: -1px; border-bottom: 2px solid transparent; color: var(--sx-color-text-secondary); font-weight: 500; cursor: pointer; white-space: nowrap; }`
- L351: `.tabs > span:hover { color: var(--sx-color-text); } .tabs > span.on { color: var(--sx-accent); border-bottom-color: var(--sx-accent); }`
- L352: `.chip, .badge, .capsule { display: inline-flex; align-items: center; gap: 6px; height: 22px; padding: 0 9px; border-radius: 999px; font-size: 12px; font-weight: 500; background: var(--sx-color-control-pressed); color: var(--sx-color-text-secondary); white-space: nowrap; }`
- L353: `.capsule, .badge.accent { background: var(--sx-accent-gradient); color: var(--sx-accent-fg); }`
- L354: `.badge.success { background: color-mix(in srgb, var(--sx-color-success) 16%, transparent); color: var(--sx-color-success); }`
- L355: `.badge.warning { background: color-mix(in srgb, var(--sx-color-warning) 16%, transparent); color: var(--sx-color-warning); }`
- L356: `.badge.error { background: color-mix(in srgb, var(--sx-color-error) 16%, transparent); color: var(--sx-color-error); }`
- L357: `.badge.outline { background: transparent; border: 1px solid var(--sx-color-control-border); }`
- L371: `.progress { height: 6px; border-radius: 3px; background: var(--sx-color-control-pressed); overflow: hidden; width: 100%; position: relative; }`
- L372: `.progress i { display: block; height: 100%; background: var(--sx-accent-gradient); border-radius: 3px; }`
- L373: `.progress.indeterminate i { width: 35%; position: absolute; left: 20%; }`
- L374: `.progress.thin { height: 3px; } .progress.success i { background: var(--sx-color-success); } .progress.error i { background: var(--sx-color-error); }`
- L375: `.spinner { width: 16px; height: 16px; border-radius: 50%; border: 2px solid var(--sx-color-control-pressed); border-top-color: var(--sx-accent); display: inline-block; animation: spin .8s linear infinite; }`
- L387: `.card { background: var(--sx-color-bg-card); border: 1px solid var(--sx-color-border); border-radius: var(--sx-radius-md); padding: 16px; display: flex; flex-direction: column; gap: 12px; min-width: 0; }`
- L388: `.card.flat { background: transparent; } .card.inset { background: var(--sx-color-bg-inset); }`
- L389: `.card > .card-h { display: flex; align-items: center; gap: 8px; font-size: 15px; font-weight: 600; line-height: 20px; margin-bottom: 2px; }`
- L390: `.card.disabled { opacity: .45; pointer-events: none; }`
- L391: `.row { display: grid; grid-template-columns: minmax(150px, 230px) minmax(0, 1fr); gap: 8px 16px; align-items: center; }`
- L392: `.row.top { align-items: flex-start; } .row > .lbl { color: var(--sx-color-text-secondary); font-weight: 500; }`
- L393: `.row.top > .lbl { padding-top: 8px; } .row.flush { grid-template-columns: 1fr; }`
- L394: `.row .ctl { display: flex; align-items: center; gap: 8px; min-width: 0; flex-wrap: wrap; } .row .ctl.col { flex-direction: column; align-items: stretch; flex-wrap: nowrap; }`
- L395: `.banner { display: flex; align-items: center; gap: 10px; padding: 10px 12px; border-radius: var(--sx-radius-sm); border: 1px solid color-mix(in srgb, var(--c) 40%, transparent); background: color-mix(in srgb, var(--c) 12%, transparent); --c: var(--sx-accent); }`
- L396: `.banner.warning { --c: var(--sx-color-warning); } .banner.error { --c: var(--sx-color-error); } .banner.success { --c: var(--sx-color-success); } .banner > .ic:first-child { color: var(--c); font-size: 18px; }`
- L397: `.empty { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 8px; text-align: center; color: var(--sx-color-text-secondary); padding: 32px 16px; }`
- L398: `.empty .ic { font-size: 36px; color: var(--sx-color-text-tertiary); stroke-width: 1.25; } .empty .t { font-weight: 600; color: var(--sx-color-text); font-size: 14px; } .empty .s { font-size: 12px; max-width: 360px; }`
- L399: `.kv { display: grid; grid-template-columns: 180px 1fr; gap: 6px 14px; align-items: baseline; } .kv > dt { color: var(--sx-color-text-secondary); } .kv > dd { margin: 0; min-width: 0; word-break: break-all; }`
- L441: `.statusbar { flex: none; display: flex; align-items: center; gap: 12px; height: 32px; padding: 0 14px; border-top: 1px solid var(--sx-color-border); background: var(--sx-color-bg-toolbar); font-size: 12px; color: var(--sx-color-text-secondary); }`
- L442: `.toolbar { display: flex; align-items: center; gap: 4px; padding: 6px 10px; background: var(--sx-color-bg-toolbar); border-bottom: 1px solid var(--sx-color-border); flex-wrap: wrap; }`
- L443: `.toolbar.docked { border-radius: 0 0 var(--sx-radius-md) var(--sx-radius-md); }`
- L444: `.footer { flex: none; display: flex; align-items: center; gap: 8px; padding: 12px 16px; border-top: 1px solid var(--sx-color-border); background: var(--sx-color-bg-panel); }`
- L445: `.footer .spacer { flex: 1; }`
- L508: `.pill { display: inline-flex; align-items: center; gap: 8px; padding: 6px 14px; border-radius: 999px; background: rgba(15,16,20,.82); color: #fff; font-size: 12px; font-weight: 500; backdrop-filter: blur(8px); border: 1px solid rgba(255,255,255,.14); }`
- L543: `.card { container-type: inline-size; }`

## Lists, tables, trees, menus, nav (K-5)

- L359: `.chk-list { display: flex; flex-direction: column; border: 1px solid var(--sx-color-border); border-radius: var(--sx-radius-md); background: var(--sx-color-bg-inset); overflow: hidden; }`
- L360: `.chk-item { display: flex; align-items: center; gap: 12px; padding: 10px 12px; min-height: 52px; }`
- L361: `.chk-item + .chk-item { border-top: 1px solid var(--sx-color-border); }`
- L362: `.chk-item .chk-txt { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }`
- L363: `.chk-item .chk-title { font-weight: 600; }`
- L364: `.chk-item .chk-act { display: flex; align-items: center; gap: 8px; flex: none; }`
- L365: `.chk-item .chk-badge-slot { width: 130px; display: flex; justify-content: flex-end; }`
- L367: `.chk-item .chk-btn-slot { width: 170px; display: flex; justify-content: flex-end; }`
- L403: `.list { display: flex; flex-direction: column; background: var(--sx-color-bg-inset); border: 1px solid var(--sx-color-border); border-radius: var(--sx-radius-sm); padding: 4px; gap: 1px; overflow: hidden; min-height: 0; }`
- L404: `.li { display: flex; align-items: center; gap: 10px; min-height: 34px; padding: 6px 10px; border-radius: 5px; color: var(--sx-color-text); position: relative; }`
- L405: `.li:hover { background: var(--sx-color-control-hover); } .li.on { background: var(--sx-accent-subtle); } .li.on::before { content: ""; position: absolute; left: 0; top: 7px; bottom: 7px; width: 3px; border-radius: 2px; background: var(--sx-accent); }`
- L406: `.li .s { color: var(--sx-color-text-secondary); font-size: 12px; } .li .m { font-family: var(--sx-font-mono); font-size: 11px; color: var(--sx-color-text-tertiary); }`
- L407: `.li.group { font-size: 11px; text-transform: uppercase; letter-spacing: .06em; font-weight: 600; color: var(--sx-color-text-tertiary); min-height: 26px; pointer-events: none; }`
- L408: `.table { width: 100%; border-collapse: collapse; font-size: 13px; } .table th { text-align: left; padding: 8px 12px; font-size: 11px; font-weight: 600; letter-spacing: .05em; text-transform: uppercase; color: var(--sx-color-text-tertiary); border-bottom: 1px solid var(--sx-color-border); background: var(--sx-color-bg-panel); position: sticky; top: 0; white-space: nowrap; }`
- L409: `.table td { padding: 7px 12px; border-bottom: 1px solid color-mix(in srgb, var(--sx-color-border) 60%, transparent); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 360px; } .table tr:hover td { background: var(--sx-color-control-hover); } .table tr.on td { background: var(--sx-accent-subtle); } .table td.mono { font-family: var(--sx-font-mono); font-size: 12px; }`
- L410: `.tree { display: flex; flex-direction: column; gap: 1px; }`
- L411: `.tree .ti { display: flex; align-items: center; gap: 10px; height: 34px; padding: 0 10px; border-radius: var(--sx-radius-sm); color: var(--sx-color-text-secondary); font-weight: 500; cursor: pointer; position: relative; }`
- L412: `.tree .ti:hover { background: var(--sx-color-control-hover); color: var(--sx-color-text); } .tree .ti.on { background: var(--sx-accent-subtle); color: var(--sx-accent); }`
- L413: `.tree .ti.child { margin-left: 22px; height: 30px; font-weight: 400; } .tree .ti.child::before { content: ""; position: absolute; left: -12px; top: 0; bottom: 0; width: 1px; background: var(--sx-color-border); }`
- L414: `.tree .ti .ic { font-size: 16px; }`
- L417: `.menu { background: var(--sx-color-bg-elevated); border: 1px solid var(--sx-color-border-strong); border-radius: var(--sx-radius-md); box-shadow: var(--sx-shadow-md); padding: 4px; min-width: 200px; display: inline-flex; flex-direction: column; gap: 1px; font-size: 13px; }`
- L418: `.menu .mi { display: flex; align-items: center; gap: 10px; height: 30px; padding: 0 10px; border-radius: 5px; white-space: nowrap; cursor: default; }`
- L419: `.menu .mi:hover, .menu .mi.hover { background: var(--sx-accent-gradient); color: var(--sx-accent-fg); } .menu .mi:hover .kbdt, .menu .mi.hover .kbdt { color: inherit; opacity: .8; }`
- L420: `.menu .mi .ic { color: var(--sx-accent); } .menu .mi:hover .ic, .menu .mi.hover .ic { color: inherit; }`
- L421: `.menu .mi .grow { flex: 1; } .menu .mi .kbdt { color: var(--sx-color-text-tertiary); font-size: 12px; margin-left: 24px; } .menu .mi .chk { width: 16px; display: grid; place-items: center; }`
- L422: `.menu .mi.dis { opacity: .4; pointer-events: none; } .menu .mi.bold { font-weight: 600; } .menu .mi.danger .ic { color: var(--sx-color-error); }`
- L423: `.menu .ms { height: 1px; background: var(--sx-color-separator); margin: 4px 6px; } .menu .mh { padding: 6px 10px 2px; font-size: 11px; font-weight: 600; letter-spacing: .06em; text-transform: uppercase; color: var(--sx-color-text-tertiary); }`
- L424: `.popup { background: var(--sx-color-bg-elevated); border: 1px solid var(--sx-color-border-strong); border-radius: var(--sx-radius-lg); box-shadow: var(--sx-shadow-md); padding: 12px; }`
- L425: `.tooltip { display: inline-flex; gap: 8px; align-items: center; background: var(--sx-color-bg-elevated); border: 1px solid var(--sx-color-border-strong); border-radius: 6px; box-shadow: var(--sx-shadow-sm); padding: 5px 9px; font-size: 12px; }`
- L514: `.navrail { width: 236px; flex: none; background: var(--sx-color-bg-panel); border-right: 1px solid var(--sx-color-border); padding: 8px; display: flex; flex-direction: column; gap: 1px; overflow: auto; min-height: 0; }`
- L515: `.navrail .ni { display: flex; align-items: center; gap: 12px; height: 31px; padding: 0 10px; border-radius: var(--sx-radius-sm); color: var(--sx-color-text); font-weight: 450; cursor: pointer; white-space: nowrap; }`
- L516: `.navrail .ni .ic { font-size: 16px; color: var(--sx-color-text-secondary); } .navrail .ni:hover { background: var(--sx-color-control-hover); } .navrail .ni:hover .ic { color: var(--sx-accent); }`
- L517: `.navrail .ni .chev { margin-left: auto; font-size: 13px; color: var(--sx-color-text-tertiary); } .navrail .ni.on { background: var(--sx-accent-subtle); color: var(--sx-accent); } .navrail .ni.on .ic { color: var(--sx-accent); } .navrail .ni.dis { opacity: .4; }`
- L518: `.navrail .nsep { height: 1px; background: var(--sx-color-separator); margin: 5px 6px; }`
- L519: `.hotkey-row { display: flex; align-items: center; gap: 12px; padding: 7px 12px; border-radius: var(--sx-radius-sm); } .hotkey-row:hover { background: var(--sx-color-control-hover); }`
- L520: `.tool-btn { display: flex; align-items: center; gap: 10px; height: 34px; padding: 0 10px; border-radius: var(--sx-radius-sm); border: 1px solid transparent; white-space: nowrap; } .tool-btn:hover { background: var(--sx-color-control-hover); border-color: var(--sx-color-border); } .tool-btn .ic { color: var(--sx-accent); font-size: 16px; }`
- L521: `.tool-cat { display: flex; align-items: center; gap: 10px; font-size: 11px; letter-spacing: .06em; text-transform: uppercase; font-weight: 600; color: var(--sx-color-text-tertiary); margin: 10px 0 4px; } .tool-cat::after { content: ""; flex: 1; height: 1px; background: var(--sx-color-separator); }`
- L522: `.tool-cat:first-child { margin-top: 0; }`
- L525: `.opt-bar { display: inline-flex; align-items: center; gap: 4px; padding: 4px; background: color-mix(in srgb, var(--sx-color-bg-elevated) 92%, transparent); backdrop-filter: blur(14px); border: 1px solid var(--sx-color-border-strong); border-radius: var(--sx-radius-lg); box-shadow: var(--sx-shadow-md); flex-wrap: wrap; justify-content: center; }`
- L526: `.opt-bar .picker { height: 32px; border-color: transparent; background: transparent; } .opt-bar .picker:hover { background: var(--sx-color-control-hover); }`
- L528: `.chk-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(30px, 1fr)); gap: 4px; }`
- L529: `.sw-cell { aspect-ratio: 1; border-radius: 5px; border: 1px solid var(--sx-color-border-strong); }`
- L530: `.emoji-cell { aspect-ratio: 1; display: grid; place-items: center; border-radius: 6px; font-size: 20px; } .emoji-cell:hover { background: var(--sx-color-control-hover); }`
- L531: `.fx-item { display: flex; align-items: center; gap: 10px; padding: 8px 10px; border-radius: var(--sx-radius-sm); border: 1px solid var(--sx-color-border); background: var(--sx-color-control-bg); } .fx-item:hover { background: var(--sx-color-control-hover); } .fx-item .ic { color: var(--sx-accent); }`

## Type, scroll, toast (K-6)

- L256: `.muted { color: var(--sx-color-text-secondary); } .faint { color: var(--sx-color-text-tertiary); } .success-t { color: var(--sx-color-success); } .error-t { color: var(--sx-color-error); } .warning-t { color: var(--sx-color-warning); } .accent-t { color: var(--sx-accent); }`
- L257: `.small { font-size: var(--sx-text-small-size); line-height: var(--sx-text-small-line); }`
- L258: `.caption { font-size: var(--sx-text-caption-size); line-height: var(--sx-text-caption-line); font-weight: 600; letter-spacing: .06em; text-transform: uppercase; color: var(--sx-color-text-tertiary); }`
- L259: `.semibold { font-weight: 600; } .medium { font-weight: 500; }`
- L260: `.ellipsis { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }`
- L261: `.title { font-size: var(--sx-text-title-size); line-height: var(--sx-text-title-line); font-weight: 600; letter-spacing: -0.01em; }`
- L262: `.heading { font-size: var(--sx-text-heading-size); line-height: var(--sx-text-heading-line); font-weight: 600; }`
- L488: `.toast { background: var(--sx-color-bg-elevated); border: 1px solid var(--sx-color-border-strong); border-radius: var(--sx-radius-lg); box-shadow: var(--sx-shadow-lg); overflow: hidden; display: flex; flex-direction: column; }`
- L489: `.toast .body { padding: 12px 14px; display: flex; gap: 10px; align-items: flex-start; } .toast .actions { display: flex; border-top: 1px solid var(--sx-color-border); } .toast .actions span { flex: 1; display: flex; flex-direction: column; align-items: center; gap: 4px; padding: 8px 4px; font-size: 11px; color: var(--sx-color-text-secondary); } .toast .actions span + span { border-left: 1px solid var(--sx-color-border); } .toast .actions span:hover { background: var(--sx-color-control-hover); color: var(--sx-color-text); } .toast .actions .ic { font-size: 16px; color: var(--sx-accent); }`
- L490: `.inline-toast { display: inline-flex; align-items: center; gap: 12px; background: var(--sx-color-bg-elevated); border: 1px solid var(--sx-color-border-strong); border-radius: var(--sx-radius-md); box-shadow: var(--sx-shadow-md); padding: 10px 14px; }`
- L503: `.scroll { overflow: auto; min-height: 0; }`
- L509: `.hud-text { font: 500 11px/1.35 var(--sx-font-mono); color: #fff; background: rgba(15,16,20,.82); padding: 5px 8px; border-radius: 5px; }`
