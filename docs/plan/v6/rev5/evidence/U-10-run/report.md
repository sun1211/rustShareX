# Resource measurements

## size

commit `4adcb05f`, macOS 27.3, Apple M1, 1 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T4a | 49.88 | 49.88 | 49.88 | 49.88 |
| T4b-gzip | 21.81 | 21.81 | 21.81 | 21.81 |
| T4b-xz | 14.57 | 14.57 | 14.57 | 14.57 |
| binary_bytes | 49884128.00 | 49884128.00 | 49884128.00 | 49884128.00 |
| gzip_bytes | 21807498.00 | 21807498.00 | 21807498.00 | 21807498.00 |
| section___DATA.__bss_bytes | 17448.00 | 17448.00 | 17448.00 | 17448.00 |
| section___DATA.__common_bytes | 168.00 | 168.00 | 168.00 | 168.00 |
| section___DATA.__data_bytes | 223712.00 | 223712.00 | 223712.00 | 223712.00 |
| section___DATA.__la_symbol_ptr_bytes | 4608.00 | 4608.00 | 4608.00 | 4608.00 |
| section___DATA.__thread_bss_bytes | 752.00 | 752.00 | 752.00 | 752.00 |
| section___DATA.__thread_data_bytes | 305.00 | 305.00 | 305.00 | 305.00 |
| section___DATA.__thread_vars_bytes | 720.00 | 720.00 | 720.00 | 720.00 |
| section___DATA_CONST.__cfstring_bytes | 64.00 | 64.00 | 64.00 | 64.00 |
| section___DATA_CONST.__const_bytes | 1195008.00 | 1195008.00 | 1195008.00 | 1195008.00 |
| section___DATA_CONST.__got_bytes | 888.00 | 888.00 | 888.00 | 888.00 |
| section___TEXT.__const_bytes | 14403912.00 | 14403912.00 | 14403912.00 | 14403912.00 |
| section___TEXT.__cstring_bytes | 360241.00 | 360241.00 | 360241.00 | 360241.00 |
| section___TEXT.__eh_frame_bytes | 2131896.00 | 2131896.00 | 2131896.00 | 2131896.00 |
| section___TEXT.__gcc_except_tab_bytes | 1115404.00 | 1115404.00 | 1115404.00 | 1115404.00 |
| section___TEXT.__stub_helper_bytes | 6936.00 | 6936.00 | 6936.00 | 6936.00 |
| section___TEXT.__stubs_bytes | 6960.00 | 6960.00 | 6960.00 | 6960.00 |
| section___TEXT.__text_bytes | 29499480.00 | 29499480.00 | 29499480.00 | 29499480.00 |
| section___TEXT.__unwind_info_bytes | 382920.00 | 382920.00 | 382920.00 | 382920.00 |
| segment___DATA_CONST_bytes | 1196032.00 | 1196032.00 | 1196032.00 | 1196032.00 |
| segment___DATA_bytes | 262144.00 | 262144.00 | 262144.00 | 262144.00 |
| segment___LINKEDIT_bytes | 540672.00 | 540672.00 | 540672.00 | 540672.00 |
| segment___PAGEZERO_bytes | 4294967296.00 | 4294967296.00 | 4294967296.00 | 4294967296.00 |
| segment___TEXT_bytes | 47923200.00 | 47923200.00 | 47923200.00 | 47923200.00 |
| xz_bytes | 14570540.00 | 14570540.00 | 14570540.00 | 14570540.00 |

- no `.app` bundle was given (`--app <path>`): T4c is not measured (needs card R9-11)

## Gates

```text
skip  T1a: not measured
skip  T1b: not measured
skip  T1c: not measured
skip  T1d: not measured
skip  T1e: not measured
skip  T2a: not measured
skip  T2b: not measured
skip  T2c: not measured
skip  T2d: not measured
skip  T3a: not measured
skip  T3b: not measured
skip  T3c: not measured
skip  T3d: not measured
skip  T3e: not measured
skip  T3f: not measured
FAIL  T4a: 49.88 MB is above the hard gate 38 MB (scenario size; min 49.88 / median 49.88 / max 49.88)
FAIL  T4b-gzip: 21.81 MB is above the hard gate 17 MB (scenario size; min 21.81 / median 21.81 / max 21.81)
FAIL  T4b-xz: 14.57 MB is above the hard gate 11 MB (scenario size; min 14.57 / median 14.57 / max 14.57)
skip  T4c: not measured
ok    T4d: 49.88 MB (scenario size; min 49.88 / median 49.88 / max 49.88)
```
