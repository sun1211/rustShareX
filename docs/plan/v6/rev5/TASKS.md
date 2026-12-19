# Rev 5 ledger (`TASKS.md`)

- **Plan:** `docs/plan/v7/plan_v6_rev5_remain.md` (the owner placed it there; it is the only copy, `docs/plan/v6/rev5/PLAN.md` is not created).
- **Started:** 2026-12-19 · **Branch:** `rust_migrate` · **Base commit of this ledger:** `58664e0a` (the plan says `052141c4` on branch `v6/resource`; that branch was merged by `f1997a50`, so 194 commits and rows E-24 … E-36 are newer than the plan's snapshot).
- **Mode:** one agent, directly, no sub-agent (plan §1 EXECUTION MODE; the owner repeated it on 2026-12-19: "do it your self, do not assign for any sub agent, sub ai").
- **Attempt budget:** 2 (plan D17 default until answered).
- **States:** `DONE` · `PARTIAL` · `NOT STARTED` · `IN PROGRESS` · `BLOCKED-BY <x>` · `STUCK` · `NOT VERIFIED` · `awaiting-verdict`. `DONE` needs every RP line of V6 §12.2 shown PASS (V6 §12.1 rule 1); a row with a missing RP line is `PARTIAL` and the missing line has its own row in Part C (plan RK-1, R10).

## Checkpoint (after U-11 block)

| | Part A (63 original rows) | Part B (57 cards) | Part C (new rows) |
|---|---|---|---|
| DONE | 12 | 16 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-01, U-04, U-07, U-08, U-10, C-02, C-03, C-04) | 6 |
| PARTIAL | 24 | 5 | 3 |
| NOT STARTED | 6 | 12 | 21 |
| BLOCKED-BY | 19 | 23 | 0 |
| NOT VERIFIED | 2 | 0 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **30** |

Total rows = 63 + 57 + 30 = **150**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 16 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-01, U-04, U-07, U-08, U-10, C-02, C-03, C-04) | 6 |
| PARTIAL | 24 | 5 | 3 |
| NOT STARTED | 6 | 12 | 21 |
| BLOCKED-BY | 19 | 23 | 0 |
| NOT VERIFIED | 2 | 0 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **30** |

Total rows = 63 + 57 + 30 = **150**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 16 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-01, U-04, U-07, U-08, U-10, C-02, C-03, C-04) | 6 |
| PARTIAL | 24 | 5 | 3 |
| NOT STARTED | 6 | 13 | 21 |
| BLOCKED-BY | 19 | 22 | 0 |
| NOT VERIFIED | 2 | 0 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **30** |

Total rows = 63 + 57 + 30 = **150**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 16 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-01, U-04, U-07, U-08, U-10, C-02, C-03, C-04) | 6 |
| PARTIAL | 24 | 5 | 3 |
| NOT STARTED | 6 | 13 | 21 |
| BLOCKED-BY | 19 | 22 | 0 |
| NOT VERIFIED | 2 | 0 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **30** |

Total rows = 63 + 57 + 30 = **150**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 16 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-01, U-04, U-07, U-08, U-10, C-02, C-03, C-04) | 6 |
| PARTIAL | 24 | 4 | 3 |
| NOT STARTED | 6 | 14 | 21 |
| BLOCKED-BY | 19 | 22 | 0 |
| NOT VERIFIED | 2 | 0 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **30** |

Total rows = 63 + 57 + 30 = **150**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 16 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-01, U-04, U-07, U-08, U-10, C-02, C-03, C-04) | 6 |
| PARTIAL | 24 | 4 | 3 |
| NOT STARTED | 6 | 14 | 21 |
| BLOCKED-BY | 19 | 22 | 0 |
| NOT VERIFIED | 2 | 0 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **30** |

Total rows = 63 + 57 + 30 = **150**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 16 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-01, U-04, U-07, U-08, U-10, C-02, C-03, C-04) | 6 |
| PARTIAL | 24 | 3 | 3 |
| NOT STARTED | 6 | 15 | 21 |
| BLOCKED-BY | 19 | 22 | 0 |
| NOT VERIFIED | 2 | 0 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **30** |

Total rows = 63 + 57 + 30 = **150**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 16 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-01, U-04, U-07, U-08, U-10, C-02, C-03, C-04) | 6 |
| PARTIAL | 24 | 3 | 3 |
| NOT STARTED | 6 | 15 | 21 |
| BLOCKED-BY | 19 | 22 | 0 |
| NOT VERIFIED | 2 | 0 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **30** |

Total rows = 63 + 57 + 30 = **150**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 16 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-01, U-04, U-07, U-08, U-10, C-02, C-03, C-04) | 6 |
| PARTIAL | 24 | 3 | 3 |
| NOT STARTED | 7 | 15 | 21 |
| BLOCKED-BY | 19 | 22 | 0 |
| NOT VERIFIED | 1 | 0 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **30** |

Total rows = 63 + 57 + 30 = **150**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 16 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-01, U-04, U-07, U-08, U-10, C-02, C-03, C-04) | 6 |
| PARTIAL | 24 | 3 | 3 |
| NOT STARTED | 8 | 15 | 21 |
| BLOCKED-BY | 19 | 22 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **30** |

Total rows = 63 + 57 + 30 = **150**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 15 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-01, U-04, U-07, U-08, U-10, C-02, C-03) | 6 |
| PARTIAL | 24 | 3 | 3 |
| NOT STARTED | 8 | 16 | 21 |
| BLOCKED-BY | 19 | 22 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **30** |

Total rows = 63 + 57 + 30 = **150**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 14 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-01, U-04, U-07, U-08, U-10, C-02) | 6 |
| PARTIAL | 24 | 3 | 3 |
| NOT STARTED | 8 | 17 | 21 |
| BLOCKED-BY | 19 | 22 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **30** |

Total rows = 63 + 57 + 30 = **150**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 13 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-01, U-04, U-07, U-08, U-10) | 6 |
| PARTIAL | 24 | 3 | 3 |
| NOT STARTED | 8 | 18 | 21 |
| BLOCKED-BY | 19 | 22 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **30** |

Total rows = 63 + 57 + 30 = **150**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 13 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-01, U-04, U-07, U-08, U-10) | 5 |
| PARTIAL | 24 | 3 | 3 |
| NOT STARTED | 8 | 18 | 22 |
| BLOCKED-BY | 19 | 22 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **30** |

Total rows = 63 + 57 + 30 = **150**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 13 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-01, U-04, U-07, U-08, U-10) | 5 |
| PARTIAL | 24 | 3 | 3 |
| NOT STARTED | 8 | 18 | 22 |
| BLOCKED-BY | 19 | 22 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **30** |

Total rows = 63 + 57 + 30 = **150**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 13 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-01, U-04, U-07, U-08, U-10) | 5 |
| PARTIAL | 23 | 3 | 3 |
| NOT STARTED | 9 | 18 | 22 |
| BLOCKED-BY | 19 | 22 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **30** |

Total rows = 63 + 57 + 30 = **150**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 13 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-01, U-04, U-07, U-08, U-10) | 5 |
| PARTIAL | 23 | 2 | 3 |
| NOT STARTED | 9 | 21 | 20 |
| BLOCKED-BY | 19 | 20 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **28** |

Total rows = 63 + 57 + 28 = **148**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 13 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-01, U-04, U-07, U-08, U-10) | 5 |
| PARTIAL | 23 | 2 | 1 |
| NOT STARTED | 9 | 21 | 20 |
| BLOCKED-BY | 19 | 20 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **28** |

Total rows = 63 + 57 + 28 = **148**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 12 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-01, U-04, U-07, U-10) | 5 |
| PARTIAL | 23 | 2 | 1 |
| NOT STARTED | 9 | 22 | 20 |
| BLOCKED-BY | 19 | 20 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **28** |

Total rows = 63 + 57 + 28 = **148**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 11 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-01, U-04, U-10) | 5 |
| PARTIAL | 23 | 2 | 1 |
| NOT STARTED | 9 | 23 | 20 |
| BLOCKED-BY | 19 | 20 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **28** |

Total rows = 63 + 57 + 28 = **148**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 10 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-01, U-10) | 5 |
| PARTIAL | 23 | 2 | 1 |
| NOT STARTED | 9 | 24 | 20 |
| BLOCKED-BY | 19 | 20 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **28** |

Total rows = 63 + 57 + 28 = **148**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 9 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-10) | 5 |
| PARTIAL | 23 | 2 | 1 |
| NOT STARTED | 9 | 25 | 20 |
| BLOCKED-BY | 19 | 20 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **28** |

Total rows = 63 + 57 + 28 = **148**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 9 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-10) | 5 |
| PARTIAL | 23 | 2 | 1 |
| NOT STARTED | 9 | 25 | 20 |
| BLOCKED-BY | 19 | 20 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **28** |

Total rows = 63 + 57 + 28 = **148**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 9 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-10) | 5 |
| PARTIAL | 23 | 1 | 1 |
| NOT STARTED | 9 | 26 | 20 |
| BLOCKED-BY | 19 | 20 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **28** |

Total rows = 63 + 57 + 28 = **148**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 9 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, F-04, U-10) | 5 |
| PARTIAL | 23 | 1 | 0 |
| NOT STARTED | 9 | 26 | 20 |
| BLOCKED-BY | 19 | 20 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **28** |

Total rows = 63 + 57 + 28 = **148**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 8 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, U-10) | 4 |
| PARTIAL | 23 | 1 | 0 |
| NOT STARTED | 9 | 27 | 21 |
| BLOCKED-BY | 19 | 20 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **25** |

Total rows = 63 + 57 + 25 = **145**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 8 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, U-10) | 4 |
| PARTIAL | 23 | 0 | 0 |
| NOT STARTED | 9 | 27 | 21 |
| BLOCKED-BY | 19 | 21 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **25** |

Total rows = 63 + 57 + 25 = **145**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 8 (P-01, P-02, P-03, P-04, P-05, F-01, F-02, U-10) | 4 |
| PARTIAL | 23 | 0 | 0 |
| NOT STARTED | 9 | 27 | 21 |
| BLOCKED-BY | 19 | 21 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **25** |

Total rows = 63 + 57 + 25 = **145**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 7 (P-01, P-03, P-04, P-05, F-01, F-02, U-10) | 4 |
| PARTIAL | 23 | 1 | 0 |
| NOT STARTED | 9 | 27 | 21 |
| BLOCKED-BY | 19 | 21 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **25** |

Total rows = 63 + 57 + 25 = **145**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 7 (P-01, P-03, P-04, P-05, F-01, F-02, U-10) | 3 |
| PARTIAL | 23 | 1 | 0 |
| NOT STARTED | 9 | 27 | 22 |
| BLOCKED-BY | 19 | 21 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **25** |

Total rows = 63 + 57 + 25 = **145**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 7 (P-01, P-03, P-04, P-05, F-01, F-02, U-10) | 3 |
| PARTIAL | 23 | 1 | 0 |
| NOT STARTED | 9 | 27 | 22 |
| BLOCKED-BY | 19 | 21 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **25** |

Total rows = 63 + 57 + 25 = **145**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 7 (P-01, P-03, P-04, P-05, F-01, F-02, U-10) | 3 |
| PARTIAL | 23 | 1 | 0 |
| NOT STARTED | 9 | 27 | 22 |
| BLOCKED-BY | 19 | 21 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **25** |

Total rows = 63 + 57 + 25 = **145**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 7 (P-01, P-03, P-04, P-05, F-01, F-02, U-10) | 3 |
| PARTIAL | 23 | 1 | 0 |
| NOT STARTED | 9 | 26 | 22 |
| BLOCKED-BY | 19 | 22 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **25** |

Total rows = 63 + 57 + 25 = **145**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 7 (P-01, P-03, P-04, P-05, F-01, F-02, U-10) | 3 |
| PARTIAL | 23 | 1 | 0 |
| NOT STARTED | 9 | 26 | 22 |
| BLOCKED-BY | 19 | 22 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **25** |

Total rows = 63 + 57 + 25 = **145**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 12 | 6 (P-01, P-03, P-04, F-01, F-02, U-10) | 3 |
| PARTIAL | 23 | 2 | 0 |
| NOT STARTED | 9 | 26 | 21 |
| BLOCKED-BY | 19 | 22 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **24** |

Total rows = 63 + 57 + 24 = **144**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 11 | 6 (P-01, P-03, P-04, F-01, F-02, U-10) | 3 |
| PARTIAL | 23 | 2 | 0 |
| NOT STARTED | 10 | 26 | 21 |
| BLOCKED-BY | 19 | 22 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **24** |

Total rows = 63 + 57 + 24 = **144**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 11 | 5 (P-01, P-03, P-04, F-01, F-02) | 3 |
| PARTIAL | 23 | 2 | 0 |
| NOT STARTED | 10 | 27 | 21 |
| BLOCKED-BY | 19 | 22 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **24** |

Total rows = 63 + 57 + 24 = **144**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 11 | 5 (P-01, P-03, P-04, F-01, F-02) | 3 |
| PARTIAL | 23 | 1 | 0 |
| NOT STARTED | 10 | 28 | 21 |
| BLOCKED-BY | 19 | 22 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **24** |

Total rows = 63 + 57 + 24 = **144**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 11 | 5 (P-01, P-03, P-04, F-01, F-02) | 2 |
| PARTIAL | 23 | 1 | 0 |
| NOT STARTED | 10 | 28 | 20 |
| BLOCKED-BY | 19 | 22 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **22** |

Total rows = 63 + 57 + 22 = **142**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 11 | 5 (P-01, P-03, P-04, F-01, F-02) | 2 |
| PARTIAL | 23 | 0 | 0 |
| NOT STARTED | 10 | 29 | 20 |
| BLOCKED-BY | 19 | 22 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **22** |

Total rows = 63 + 57 + 22 = **142**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 11 | 4 (P-01, P-03, F-01, F-02) | 2 |
| PARTIAL | 23 | 0 | 0 |
| NOT STARTED | 10 | 30 | 20 |
| BLOCKED-BY | 19 | 22 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **22** |

Total rows = 63 + 57 + 22 = **142**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 11 | 4 (P-01, P-03, F-01, F-02) | 1 |
| PARTIAL | 23 | 0 | 0 |
| NOT STARTED | 10 | 30 | 19 |
| BLOCKED-BY | 19 | 22 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **20** |

Total rows = 63 + 57 + 20 = **140**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 11 | 3 (P-01, P-03, F-02) | 1 |
| PARTIAL | 23 | 1 | 0 |
| NOT STARTED | 10 | 30 | 19 |
| BLOCKED-BY | 19 | 22 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **20** |

Total rows = 63 + 57 + 20 = **140**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 11 | 3 (P-01, P-03, F-02) | 0 |
| PARTIAL | 23 | 1 | 0 |
| NOT STARTED | 10 | 30 | 20 |
| BLOCKED-BY | 19 | 22 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **20** |

Total rows = 63 + 57 + 20 = **140**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 11 | 3 (P-01, P-03, F-02) | 0 |
| PARTIAL | 23 | 0 | 0 |
| NOT STARTED | 10 | 31 | 19 |
| BLOCKED-BY | 19 | 22 | 0 |
| DROPPED | 0 | 1 | 0 |
| **Total** | **63** | **57** | **19** |

Total rows = 63 + 57 + 19 = **139**. Counts are produced by `ledger.py` over this file (script output saved in `rev5/evidence/`), not by hand.

---|---|---|---|
| DONE | 11 | 2 (P-01, P-03) | 0 |
| PARTIAL | 23 | 0 | 0 |
| NOT STARTED | 10 | 32 | 19 |
| BLOCKED-BY | 19 (I-02) | 22 (19 by I-02; P-06 by P-02+P-04; K-01 by P-02+P-05; F-03 by P-07+D26) | 0 |
| DROPPED (owner, quoted) | 0 | 1 (U-09) | 0 |
| **Total** | **63** | **57** | **19** |

Counts are produced by a script over this file (`rev5/evidence/P-03-count.txt`; the P-01 counts are in `P-01-count.txt`), not by hand.

Total rows = 63 + 57 + 19 = **139** (unchanged by P-03). Previous total (plan §7 on paper) = 63 + 57 = 120; the 19 new rows are N-01 … N-19 (Part C), each from a missing RP line found by P-01.

---

## Part A · the original rows E-00 … E-62

`closed by` names the Rev 5 card or the Part C row that closes the gap. Evidence paths are under `docs/plan/v6/` unless they start with `rev5/`.

| id | title | state | reason (verbatim from the handoff where quoted) | evidence | closed by |
|---|---|---|---|---|---|
| E-00 | pre-flight | DONE | "PF-1 … PF-15 read on the real machine; PF-16 is red on purpose, P0 turns it green" | `handoffs/E-00.md` table | — |
| E-01 | P0 green starting line | PARTIAL | P0.1 … P0.6 DONE; "E-01 / P0.7 (two green passes of `ci`, `e2e`, `e2e --visual`) **OPEN**". There is no `handoffs/E-01.md`; the P0 record is `P0-red-list.md` + `handoffs/P0/` | `handoffs/E-02.md` §7; `handoffs/P0-red-list.md`; `handoffs/flakes.md` | N-01, N-19 |
| E-02 | P1 `cargo xtask resource` | DONE | 5 of 5 checks PASS (§2); short windows and `wake-main` limits stated in §6 | `handoffs/E-02.md` §2, §6 | — |
| E-03 | P2 perf marks | DONE | all three RP lines PASS (§2). EC11 read in §4: `idle-real` 75 MB against E-02's 51 MB, "not a verdict"; the +30 s reading is explained later by G-20 (E-09: 74 MB at +30 s, 48–49 MB at the end) | `handoffs/E-03.md` §2, §4 | P-04 (D16) |
| E-04 | P2b `app.counters` | DONE | both RP lines PASS (`app_counters_answers_after_a_silent_start` 3 of 3; `strings $BIN \| grep -c app.counters` → `0`) | `handoffs/E-04.md` §2 | — |
| E-05 | P3 allocation tracer | DONE | both Accept lines ticked with traces | `alloc-trace-start-up.md` | — |
| E-06 | B0 spike G0 | DONE | table and decision written; "owner sign-off pending at E-37, STOP-6"; V1 start → tray 151.0 ms vs 150 ms is a FAIL by 1 ms | `handoffs/B0.md` §3 | I-02 |
| E-07 | B1 `UiWaker` | PARTIAL | "`cargo xtask e2e` and `--visual` results identical to P0's: **NOT DONE**" | `handoffs/E-07.md` §3 | N-02 |
| E-08 | C1 accept loop and idle audit | PARTIAL | "RR-6 … NOT DONE as the recipe"; `app_lifecycle`, `w3_int_launch` ran on a later tree; "STOP-5 recorded with a deviation to confirm" | `handoffs/E-08.md` §5, §6 | N-03 |
| E-09 | P4 baseline report | PARTIAL | ±10 % missed on T2b and T3c; T3e judged against 250 ms; one display (plan §4 G-13, G-19) | `app-resource-baseline-release-macos.md` §1, §2; `handoffs/E-09.md` | P-06, F-01 |
| E-10 | X4-1 | PARTIAL | "`cargo xtask ci` (doc checks) green: **PARTLY** … the full `ci` was not run" | `handoffs/E-10.md` §2 | N-04 |
| E-11 | P5 start-up profile | PARTIAL | RP lines PASS in the report (explained "to within 2 ms (plain) and 10 ms (`-multi`)"; children from E-22 `kidwatch`), but run after E-22/E-23 (D21) and there is no `handoffs/E-11.md` (V6 §12.1 rule 1f) | `start-up-profile-macos.md` §1, §4 | N-19, P-09, D21 |
| E-12 | L7 warm-up | PARTIAL | footprint before/after DONE (median +5 s 100 → 51 MB); "traced run, RR-5, RR-9 NOT DONE" | `handoffs/E-12.md` §4b, §5 | N-05 |
| E-13 | L6 map the system font | PARTIAL | −8.0 MB in 3 of 3 pairs; "the `cov_d_*` visual run NOT DONE (machine)" | `handoffs/E-13.md` §3 | N-06 |
| E-14 | L4 large blocks outside malloc | PARTIAL | "binary +1.3 MB (EC11 FAIL, owner decides); benches and RR-12 NOT DONE (machine)" | `handoffs/E-14.md` §4, §6 | N-07 |
| E-15 | X2 guardrail checks 1–5 | DONE | tests, mutation checks and the real-repo run shown (§5) | `handoffs/E-15.md` | — |
| E-16 | Z1 size and ratchet | DONE | tests, red checks and the §2.1 reproduction shown; "no ratchet value written (human)" | `handoffs/E-16.md` §6 | N-18 |
| E-17 | L1 thumbnails | PARTIAL | e2e soak +11.0 MB (before +1693.0 MB) PASS; "visual suites, RR-12 and OS-1 files NOT DONE" | `handoffs/E-17.md` §6, §7 | N-08 |
| E-18 | L2 shared capture buffer | PARTIAL | "RR-13, the two e2e suites and the bench NOT DONE (machine)" | `handoffs/E-18.md` §5, §6 | N-09 |
| E-19 | C2 repaint contract | PARTIAL | "RR-6, visual suites, every-window-kind sweep NOT DONE" | `handoffs/E-19.md` §5, §6 | N-10 |
| E-20 | L5 release on close | PARTIAL | "e2e accept line **FAIL (D14)**; release run, visual suites NOT DONE"; the owner's answer to that question is **not in the repo** (see `QUESTIONS.md` Q-C3) | `handoffs/E-20.md` §4, §6, §7 | N-11 |
| E-21 | C4 lazy worker pool | PARTIAL | threads 19 → 8, bench +3.9 % PASS; ""start CPU −0.01 s" **NOT MET**" | `handoffs/E-21.md` §6 | N-12 |
| E-22 | S1 no child on the start path | PARTIAL | `tray_ready` −51.5 ms DONE; "wiring test for a slow source NOT DONE; real-MDM comparison NOT VERIFIED" | `handoffs/E-22.md` §5, §6 | N-13 |
| E-23 | G1 a–c | PARTIAL | numbers 0, 0 and about −2 MB; "OS-2 NOT VERIFIED", visual suites not run | `handoffs/E-23.md` §6 | N-14 |
| E-24 | Z2 build-profile matrix | DONE | table has every column; (d) shown failing; (a) fat LTO was `awaiting-verdict`, then accepted: commit `482e40c0` "lto = "fat" for the release profile (owner decision, Z2 variant (a)): 55.79 to 49.87 MB" | `handoffs/E-24.md` §1, §6; `git show 482e40c0` | — |
| E-25 | L8 step 1 | PARTIAL | owners only for blocks < 1 KiB; tool swapped (plan D22); no `handoffs/E-25.md` | `small-allocations-start-up.md` | P-08, N-19 |
| E-26 | L3 drop pixels after save | PARTIAL | "soak ≤ S0 + 10 MB **missed by 1 MB (+11.0)**; RR-12 NOT DONE" | `handoffs/E-26.md` §4 | N-15 |
| E-27 | S2 | PARTIAL | (f) the display list made lazy (2 call sites, red check, −14.5 ms pooled); (a)–(e) "not implemented; each sized by the profile; `awaiting-verdict`" | `handoffs/E-27.md` §1, §4 | N-16, U-03, I-03 |
| E-28 | G3 memory hints, power | DONE | both options measured, neither passes the card's keep rule; "nothing was changed" (the card says: otherwise reverted and numbers in the handoff) | `handoffs/E-28-E-29.md` §1 | — |
| E-29 | G4 no frames when occluded | PARTIAL | "no code was needed (eframe 0.37 already does it, by its source)"; the real check "0 frames while occluded" NOT VERIFIED | `handoffs/E-28-E-29.md` §2 | N-17 |
| E-30 | C5 low QoS | NOT STARTED | no handoff, no commit with `Refs: V6-C5` | `rev5/evidence/P-01-git-log.txt` (no `V6-C5`) | U-06 |
| E-31 | Z3 dependency diet | PARTIAL | "analysed; no change; (a) and (d) `awaiting-verdict`" | `handoffs/E-31-E-32.md` §4 | I-03 |
| E-32 | Z4 assets | PARTIAL | "analysed; no change; (b) `awaiting-verdict`" | `handoffs/E-31-E-32.md` §4 | I-03 |
| E-33 | X1 budgets and CI job | DONE | done by U-10 (X1) | `rev5/logs/U-10-*.txt` | U-10 |
| E-34 | X3-a soak suites | NOT STARTED | "NOT STARTED (partly covered)" | `handoffs/E-33-E-36.md` | U-11 |
| E-35 | B2 ShellCore / ShellUi | PARTIAL | U-12: ShellCore in crates/shell-core; overlay requests and theme follow left (N-30) | rev5/REPORT.md section U-12 | U-12 |
| E-36 | wave-3 gate | PARTIAL | "replaced by the final verdict sessions" on `482e40c0` (one display, empty `HOME`; raw per-run files no longer exist); the wave-3 gate on the wave's last commit is I-01 | `target-verdict/README.md` §2, §6; `handoffs/E-33-E-36.md` | I-01 |
| E-37 | G0 decision | NOT STARTED | needs I-01 and the owner (STOP-6) | — | I-02 |
| E-38 | apply the verdicts | NOT STARTED | needs I-02 | — | I-03 |
| E-39 | B3 AppCore / AppUi | BLOCKED-BY I-02 | wave 4 | — | U-13 |
| E-40 | B4a own loop, one window | BLOCKED-BY I-02 | wave 4 | — | U-14 |
| E-41 | B4b several viewports | BLOCKED-BY I-02 | wave 4 | — | U-15 |
| E-42 | B4c input details | BLOCKED-BY I-02 | wave 4 | — | U-16 |
| E-43 | B4d platform behaviour | BLOCKED-BY I-02 | wave 4 | — | U-17 |
| E-44 | B5 control bridge | BLOCKED-BY I-02 | wave 4 | — | U-18 |
| E-45 | B6 lifecycle | BLOCKED-BY I-02 | wave 4 | — | U-19 |
| E-46 | B7 window contents per Up | BLOCKED-BY I-02 | wave 4 | — | U-20 |
| E-47 | B8 toast/dialog, overlay from Down | BLOCKED-BY I-02 | wave 4 | — | U-21 |
| E-48 | B9 lifecycle soak | BLOCKED-BY I-02 | wave 4 | — | U-22 |
| E-49 | B4e `host-own` default | BLOCKED-BY I-02 | wave 4 | — | U-23 |
| E-50 | X3-b | BLOCKED-BY I-02 | wave 4 | — | U-24 |
| E-51 | B10 ADR and docs | BLOCKED-BY I-02 | wave 4 | — | U-25 |
| E-52 | Z5 remove eframe | BLOCKED-BY I-02 | wave 4 | — | U-26 |
| E-53 | X4-2 docs upkeep | BLOCKED-BY I-02 | wave 4 | — | U-27 |
| E-54 | S3 tray first, no GPU | BLOCKED-BY I-02 | wave 4′ | — | U-28 |
| E-55 | C3 deferred viewports | BLOCKED-BY I-02 | wave 4′ | — | U-29 |
| E-56 | G2 toast/dialog only while shown | BLOCKED-BY I-02 | wave 4′ | — | U-30 |
| E-57 | X4-2 docs upkeep (4′) | BLOCKED-BY I-02 | wave 4′ | — | U-31 |
| E-58 | P6 final measurement | NOT STARTED | `target-verdict/README.md` is an earlier measurement, not P6 | — | C-01 |
| E-59 | G5 Windows pack | NOT VERIFIED | pack written (C-02); Windows measurement is the owner's | docs/plan/v6/handoffs/G5.md | C-02 |
| E-60 | Z6 `.app` pack | NOT VERIFIED | pack written (C-03); needs R9-11 | docs/plan/v6/handoffs/Z6.md | C-03 |
| E-61 | C6 | DONE | owner D5 = no (2026-12-15), V6 §0.5 | `PLAN_v6_improve_resource_consume.md:132-141` | C-04 |
| E-62 | final report | NOT STARTED | — | — | C-06 |

---

## Part B · the cards of the plan

Columns as plan §7: id | title | req | depends on | state | attempts | last failure | reason | evidence | next. `next` records what P-01 found; the card's CHECK step (§8.1.2) still has to prove it on the real app before a card is set `DONE, no change`.

| id | title | req | depends on | state | attempts | last failure | reason | evidence | next |
|---|---|---|---|---|---|---|---|---|---|
| P-01 | ledger reconciliation | SP-1 | — | DONE | 1/2 | — | this file | `rev5/evidence/P-01-*.txt` | — |
| P-02 | measuring environment | SP-2..4 | P-01, D24, D25 | DONE | 1/2 | — | PF lines PASS, env and RR-2 launch PASS, break-it PASS (tray_ready +675 ms with an empty HOME, +8736 ms with the real HOME); the quiet check FAILED and is waived by the owner (S1) | `rev5/evidence/P-02-*.txt` | — |
| P-03 | decision batch | R3 | — | DONE | 1/2 | — | 13 questions answered 2026-12-19 (dialog + "approve all"); Q-D26 is asked after P-07 | `rev5/QUESTIONS.md` §B, §C | — |
| P-04 | harness fixes | SP-5 | P-01, D16 | DONE | 1/2 | — | T1a by D16 (highest sample from +30 s) already in the code, now held by a test with two break-its; check lines print min / median / max; idle-matrix threads are stored and printed for every variant (the 0 was the hand-made E-09 table); real run on $BASE: 20 / 19 / 19 / 19 | `rev5/logs/P-04-*.txt`, `rev5/evidence/P-04-*` | — |
| P-05 | T3e split marks | T3e | D20, P-02 | DONE | 1/2 | — | six marks in order (e2e red then green, 5 break-its), N-23 fixed; real run in the tray state x10 twice: T3e p50 397.6 / 389.5 ms (observation: gate 150 FAIL), A/B with the window open 113.0 ms; strings app.counters = 0 | `rev5/logs/P-05-*.txt`, `rev5/evidence/P-05-*` | — |
| P-06 | re-baseline + HEAD snapshot | PROC2 | P-02, P-04, D23, D24 | PARTIAL | 1/2 | — | HEAD pass (4adcb05f) running since 20:21 on 2026-12-19 in docs/plan/v6/rev5/evidence/P-06/head; then BASE pass 1 and pass 2 (48df4d2a); D23 = accept as is; machine not quiet (S1), load saved per scenario | `rev5/evidence/P-06/` | HEAD pass, then BASE x2, then the tables |
| P-07 | soak growth attribution | T1c | P-02 | NOT STARTED | 0/2 | — | — | — | |
| P-08 | L8 step 1 finish | T1a | P-02, D22 | NOT STARTED | 0/2 | — | D22 retro-approved (answered) | — | after P-02 |
| P-09 | `$BASE` profile | T3a | D21, P-02 | NOT STARTED | 0/2 | — | D21 = accept + record `$BASE` (answered) | — | after P-02 |
| F-01 | budgets = spec (T3e) | PROC1 | D15 | DONE | 1/2 | — | every row of the budgets file equals V6 §1.2 (18 numeric rows + T4c and T4d checked for no number); T3e was already 150 / 100; E-09's verdict corrected to FAIL; T4c fixed by N-20 | `rev5/logs/F-01-*.txt`, `rev5/evidence/F-01-check.txt` | — |
| F-02 | V6 corrections appendix | CC-4 | P-01 | DONE | 1/2 | — | Appendix F (R5-1 … R5-4) added to the V6 plan with pointers at §0.2 item 0, C-11, F1, F5 and §2.2 reading 3 | `PLAN_v6_improve_resource_consume.md` Appendix F; `rev5/logs/F-02-checks.txt` | — |
| F-03 | soak growth fix | T1c | P-07, D26 | BLOCKED-BY P-07, D26 | 0/2 | — | — | — | |
| F-04 | icon buffers | — | D27 | DONE | 1/2 | — | D27 = record only (owner dialog 2026-12-19): the finding is written in REPORT.md, no code | REPORT.md section F-04; E-05 table row 1,048,576 to 1,048,592 B, 5 to 11 buffers | none; a fix needs a new card if the owner asks |
| K-01 | one RGBA buffer per grab | T1b, T3e | D18, P-02, P-05 | PARTIAL | 1/2 | — | code, unit tests (3 new, 4 break-its), gates and e2e (capture_kinds + pipeline_*: 37 passed) done, commit 54bb14a2: peak of one 1080p grab 24,883,216 B -> one frame; the real runs (RR-13, RR-5, idle-real with 2 displays) and --visual count only on a quiet machine (S5) | logs/K-01-red.txt, K-01-green.txt, K-01-breakit.txt, K-01-e2e.txt | cargo xtask resource --scenario idle-real --runs 1 --window 30 on a quiet machine; cargo xtask e2e --visual |
| U-01 | Z2 | T4a | P-01, P-02 | DONE | 1/2 | — | CHECK: no change. Cargo.toml [profile.release] has lto=fat, codegen-units=1, strip=true with a comment per setting (commit 482e40c0, owner accepted fat LTO 2026-12-19); the release build of 4adcb05f is 49,884,128 B against the table's 49,867,568 B (E-24); the panic-boundary test passes (logs/U-01-check.txt) | handoffs/E-24.md tables; rev5 logs/U-01-check.txt; evidence/P-06/head/size.txt | none; T4a stays FAIL at 49.88 MB against 38 (D13b); the (d) break-it is quoted from E-24 section 3, not re-run (it rebuilds every dependency with panic=abort) |
| U-02 | L3 | T1c, INV1 | P-07 | PARTIAL | 1/2 | — | L3 in HEAD (5d3e06b7): 4 tests green, break-it red; accept line missed at E-26 (+11.0 vs +10 MB), real run NOT VERIFIED (quiet) | rev5/REPORT.md section U-02; logs/U-02-green.txt, U-02-breakit.txt; handoffs/E-26.md | P-07 names the owner of the growth, then F-03 (D26) |
| U-03 | S2 a–f | T3a | P-02, P-09, D19 | PARTIAL | 1/2 | — | (f) in HEAD (9683b82d, befb9f69): 3 tests green, break-it red; (a)-(e) awaiting-verdict (E-27 numbers), measured pair NOT VERIFIED (quiet) | rev5/REPORT.md section U-03; logs/U-03-breakit.txt; handoffs/E-27.md | I-03 applies the verdicts on (a)-(e); quiet run of start-silent x10 |
| U-04 | G3 | T1d | P-01 | DONE | 1/2 | — | CHECK: no change. E-28 measured memory hints 0 MB and power preference +2 MB (power 0), not kept; HEAD has neither; a re-measure of T1d is a measurement and counts only on a quiet machine (S5) | handoffs/E-28-E-29.md section 3 | none; T1d is judged by P-06 on a quiet machine |
| U-05 | G4 | T2c | P-01 | BLOCKED-BY Q-D28 (owner) | 1/2 | — | measured FAIL (attempt 1): covered window still draws 15 passes in 5 s; case written and committed (quiet-only); bridge `window.state` now reports place, `occluded`, own passes and the windows; cause in part, see N-29 and Q-D28 | `rev5/REPORT.md` U-05; logs `U-05-run*.txt`, `U-05-windows.txt`, `U-05-os-occlusion.txt` | owner chooses (a) re-prove G4 after design B (recommended), (b) shell fix, (c) drop |
| U-06 | C5 | — | P-01 | BLOCKED-BY Q-D29 (owner) | 0/2 | — | read, not built: the spec contradicts the code (CPU pool has 0 users, capture and uploads share the I/O pool); options in QUESTIONS S7; both accept lines are quiet-only measurements | `rev5/QUESTIONS.md` S7; `rev5/REPORT.md` U-06 | owner chooses (a) measure with a prototype first (recommended), (b) build per job now, (c) drop |
| U-07 | Z3 | T4a | U-01 | DONE | 1/2 | — | CHECK: no change. E-31 analysed: skia features (a) need a prebuilt or a Skia build from source, rxing formats (d) at most 0.3 MB, (b) nothing to do, (c) not changed; no measured saving justifies a change | handoffs/E-31-E-32.md section 4 | none; T4a stays FAIL (D13b) |
| U-08 | Z4 | T4a | U-01 | DONE | 1/2 | — | CHECK: no change. E-32 analysed: (a) kept for the emoji picker, (b) script fonts about 0.3 MB not measured (the card calls it optional), (c) skipped by the card's rule | handoffs/E-31-E-32.md section 4 | none; T4a stays FAIL (D13b) |
| U-09 | emoji table | T4a | U-01, D13 | DROPPED | — | — | owner decision D13: declined ("compress or download the emoji table (−7 MB, declined as D13)", `target-verdict/README.md:70`) and, 2026-12-19 dialog, "Gate stays, FAIL reported": T4a stays 38 MB and is reported FAIL | `rev5/QUESTIONS.md` Q-D13b | none |
| U-10 | X1 | T4d | F-01 | DONE | 1/2 | — | scope column on all 20 rows, check --scope ci (ci rows fail, local rows warn), resource job in bench.yml, architect.md §16; 3 tests red then green, 4 break-its red, real runs incl. +3 MB red check; the GitHub run is NOT VERIFIED (owner); S4 asks what should fail a PR today | `rev5/logs/U-10-*.txt`, `rev5/evidence/U-10-run/` | owner answers S4 |
| U-11 | X3-a | T1c | U-02, F-03 | BLOCKED-BY F-03 (D26) | 0/2 | — | depends on U-02 and F-03 or its owner answer; F-03 waits for P-07's numbers and the owner's D26; the five soak cases would all be quiet-only (S5) | — | P-07 then Q-D26 then F-03 then U-11 |
| U-12 | B2 | INV2 | P-01 | PARTIAL | 1/2 | — | core crate, 3 core tests, unedited shell tests, 24 dependents, gates, 14 e2e suites and visual_shell done; rest of e2e and visual NOT VERIFIED (N-04) | rev5/REPORT.md section U-12; logs/U-12-*.txt | N-04 full ci; U-13 adds ShowOverlay and HideOverlay (N-30) |
| U-13 | B3 AppCore / AppUi | per V6 | I-02 | BLOCKED-BY I-02 | 0/2 | — | — | — | |
| U-14 | B4a | per V6 | I-02, U-13 | BLOCKED-BY I-02 | 0/2 | — | — | — | |
| U-15 | B4b | per V6 | I-02, U-14 | BLOCKED-BY I-02 | 0/2 | — | — | — | |
| U-16 | B4c | per V6 | I-02, U-15 | BLOCKED-BY I-02 | 0/2 | — | — | — | |
| U-17 | B4d | per V6 | I-02, U-16 | BLOCKED-BY I-02 | 0/2 | — | — | — | |
| U-18 | B5 | per V6 | I-02, U-17 | BLOCKED-BY I-02 | 0/2 | — | — | — | |
| U-19 | B6 | per V6 | I-02, U-18 | BLOCKED-BY I-02 | 0/2 | — | — | — | |
| U-20 | B7 | per V6 | I-02, U-19 | BLOCKED-BY I-02 | 0/2 | — | — | — | |
| U-21 | B8 | per V6 | I-02, U-20 | BLOCKED-BY I-02 | 0/2 | — | input from P-05: the tray-state T3e is 390 to 398 ms against 150 (N-25), 113 ms with the window open | — |  |
| U-22 | B9 | per V6 | I-02, U-21 | BLOCKED-BY I-02 | 0/2 | — | — | — | |
| U-23 | B4e | per V6 | I-02, U-22 | BLOCKED-BY I-02 | 0/2 | — | — | — | |
| U-24 | X3-b | per V6 | I-02, U-23 | BLOCKED-BY I-02 | 0/2 | — | — | — | |
| U-25 | B10 | per V6 | I-02, U-24 | BLOCKED-BY I-02 | 0/2 | — | — | — | |
| U-26 | Z5 | per V6 | I-02, U-25 | BLOCKED-BY I-02 | 0/2 | — | — | — | |
| U-27 | X4-2 | per V6 | I-02, U-26 | BLOCKED-BY I-02 | 0/2 | — | — | — | |
| U-28 | S3 | per V6 | I-02 | BLOCKED-BY I-02 | 0/2 | — | — | — | |
| U-29 | C3 | per V6 | I-02, U-28 | BLOCKED-BY I-02 | 0/2 | — | — | — | |
| U-30 | G2 | per V6 | I-02, U-29 | BLOCKED-BY I-02 | 0/2 | — | — | — | |
| U-31 | X4-2 (4′) | per V6 | I-02, U-30 | BLOCKED-BY I-02 | 0/2 | — | — | — | |
| I-01 | wave-3 gate | all | I-04b | NOT STARTED | 0/2 | — | — | — | |
| I-02 | G0 decision | CC-2 | I-01 | NOT STARTED | — | — | owner STOP-6 | — | |
| I-03 | apply verdicts | — | I-02 | NOT STARTED | 0/2 | — | — | — | |
| I-04a | STEP 2 re-run after P/F/K | all | P, F, K cards | NOT STARTED | 0/2 | — | — | — | |
| I-04b | STEP 2 re-run after U-01 … U-12 | all | U-01 … U-12 | NOT STARTED | 0/2 | — | — | — | |
| I-04c | STEP 2 re-run after wave 4 or 4′ | all | wave 4 or 4′ | NOT STARTED | 0/2 | — | — | — | |
| C-01 | final measurement | all | I-04c | NOT STARTED | 0/2 | — | — | — | |
| C-02 | G5 pack | — | — | DONE | 1/2 | — | pack written; E-59 stays NOT VERIFIED (owner) | docs/plan/v6/handoffs/G5.md; rev5/REPORT.md section C-02 | owner runs the pack on Windows |
| C-03 | Z6 pack | — | — | DONE | 1/2 | — | pack written; E-60 stays NOT VERIFIED (owner) until R9-11 | docs/plan/v6/handoffs/Z6.md; logs/C-02-size-command.txt | owner runs the pack after R9-11 |
| C-04 | C6 closed | — | — | DONE | 1/2 | — | the V6 board row already says D5 = no | PLAN_v6_improve_resource_consume.md:973 and :941; rev5/REPORT.md section C-04 |  |
| C-05 | sign-offs | INV2 | cards | NOT STARTED | — | — | owner | — | |
| C-06 | final report | all | C-01 … C-05 | NOT STARTED | 0/2 | — | — | — | |

**Count check (plan §7.2):** 9 P + 4 F + 1 K + 31 U + 6 I + 6 C = **57**. Rows above, one per id: P-01 … P-09 (9), F-01 … F-04 (4), K-01 (1), U-01 … U-31 (31), I-01, I-02, I-03, I-04a, I-04b, I-04c (6), C-01 … C-06 (6) = **57**. Equal.

---

## Part C · NEW rows from P-01 (RK-1, R10): the RP lines the handoffs say are not done

Every row must be `DONE` or `NOT VERIFIED (+ command)` before I-01 (plan RK-1). Several rows share one run: **one** `cargo xtask e2e` + `cargo xtask e2e --visual` on a clean tree at one commit, with both displays on and an idle Mac, closes the visual and e2e lines of N-02, N-06, N-08, N-10, N-11, N-14; each row still gets its own quoted result.

| id | from | missing line (quoted) | command | state | evidence |
|---|---|---|---|---|---|
| N-01 | E-01 | P0.7 "two green passes of `ci`, `e2e`, `e2e --visual`" | `cargo xtask ci`; `cargo xtask e2e`; `cargo xtask e2e --visual` (twice in a row, idle Mac, both displays) | NOT STARTED | `handoffs/E-02.md` §7 |
| N-02 | E-07 | "`cargo xtask e2e` and `--visual` results identical to P0's" | as N-01, compared with P0's counts | NOT STARTED | `handoffs/E-07.md` §3 |
| N-03 | E-08 | RR-6 second-launch wake; `app_lifecycle` and `w3_int_launch` on a tree that holds E-08; the STOP-5 deviation to confirm | RR-6; `cargo xtask e2e --suite app_lifecycle --suite w3_int_launch` | NOT STARTED | `handoffs/E-08.md` §5, §6 |
| N-04 | E-10 | the full `cargo xtask ci` | `cargo xtask ci` | NOT STARTED | `handoffs/E-10.md` §2 |
| N-05 | E-12 | traced run, RR-5 first-grab latency (p50 not worse than `$BASE` + 10 ms), RR-9 no-permission run | RR-5 ×10 with the P-05 marks; RR-9 | NOT STARTED | `handoffs/E-12.md` §4b |
| N-06 | E-13 | `cov_d_*` visual suites, no baseline file changed | `cargo xtask e2e --visual` | NOT STARTED | `handoffs/E-13.md` §3 |
| N-07 | E-14 | the imaging-bench line (medians within 5 %), RR-12, and the owner's answer on the +1.3 MB (EC11) | `cargo xtask budget`; RR-12 | NOT STARTED | `handoffs/E-14.md` §4, §5 |
| N-08 | E-17 | visual suites, RR-12 (≤ S0 + 20 MB), sign-off OS-1 files | `cargo xtask e2e --visual`; RR-12 | NOT STARTED | `handoffs/E-17.md` §6 |
| N-09 | E-18 | RR-13 peak over one real capture (`$BASE` against HEAD), `capture_kinds` and `pipeline` e2e, bench line | RR-13; `cargo xtask e2e --suite capture_kinds --suite pipeline` | NOT STARTED | `handoffs/E-18.md` §5 |
| N-10 | E-19 | RR-6 CPU with the main window open (≤ 0.05 %), visual suites, every-window-kind sweep | RR-6 + `top -l 2 -s 60`; `--visual` | NOT STARTED | `handoffs/E-19.md` §5 |
| N-11 | E-20 | five RR-6/RR-7 cycles on the release build, visual suites; the accept line is a FAIL until the owner confirms the floor (Q-C3) | RR-6, RR-7 ×5, 90 s settle, `footprint -p` | NOT STARTED | `handoffs/E-20.md` §6 |
| N-12 | E-21 | "start CPU −0.01 s" NOT MET (measured 0); visual and timing items | `cargo xtask resource --scenario start-silent --runs 10` before/after | NOT STARTED | `handoffs/E-21.md` §6 |
| N-13 | E-22 | `start_does_not_wait_for_the_policy_read` wiring test; real-MDM comparison (owner-run list) | `cargo test -p sharex-desktop --test wiring_start_bounds`; MDM: owner | NOT STARTED | `handoffs/E-22.md` §5 |
| N-14 | E-23 | visual suites; sign-off OS-2 (10 minutes of resize and drag, eyes needed: owner) | `cargo xtask e2e --visual` | NOT STARTED | `handoffs/E-23.md` §6 |
| N-15 | E-26 | RR-12 on a release build; soak +11.0 MB against ≤ S0 + 10 MB; a soak with failing uploads | RR-12; e2e `idle_release` | NOT STARTED | `handoffs/E-26.md` §4 |
| N-16 | E-27 | (a)–(e) `awaiting-verdict` → I-03; the full `cargo xtask e2e` the row asks for | `cargo xtask e2e` | NOT STARTED | `handoffs/E-27.md` §3, §4 |
| N-17 | E-29 | "0 frames while occluded" with the window behind Finder, `-NSAppSleepDisabled YES` | e2e `ui.inspect` frame counter over 5 s; Finder activated by `osascript` | NOT STARTED | `handoffs/E-28-E-29.md` §2 |
| N-18 | E-16 | no ratchet value is written (`--update-ratchet` is "a human's command"); T4d reads `ok` without it (owner answer S4, 2026-12-19: T4d is the size guard of the CI job, so until a person runs `cargo xtask resource --scenario size --update-ratchet` on the accepted release the job cannot fail on size; the +3 MB copy passes, `logs/S4-real-run.txt`) | `cargo xtask resource --check` | DONE (owner: "approve your suggest"; ratchet 49.885 MB from the release build of `4adcb05f`; the +3 MB copy fails T4d; commit `e5ab276a`, `logs/N-18-ratchet.txt`; the hosted runner may differ by more than the 0.1 MB tolerance, its first run will say) | `handoffs/E-16.md` §6 |
| N-19 | E-01, E-11, E-25 | no `handoffs/E-01.md`, `E-11.md`, `E-25.md` (V6 §12.1 rule 1f: handoff and board row in the same commit) | `ls docs/plan/v6/handoffs/` | NOT STARTED | `rev5/evidence/P-01-handoff-states.txt` |
| N-20 | F-01 step 4 | the budgets row `T4c` has `goal = 38.0`; V6:196 gives the hard gate "≤ binary + 2 MB" and the goal "–" (no number): a value the spec does not have (R2) | extend `the_budgets_file_matches_the_plan_gates` with T4c (no goal), red first, then remove the goal | DONE | `rev5/logs/N-20-*.txt`, `rev5/evidence/N-20-check.txt` |
| N-21 | P-02 step 3, D25 | `cargo xtask resource` launched the app with the real `HOME` (`spawn` set only the four `SHAREX_*` variables), so a new release binary stops on a Keychain dialog inside the latency being measured; D25 (owner, 2026-12-19) says every timed launch gets an empty `HOME` | test `a_timed_launch_runs_with_an_empty_home_of_its_own` red first, then `HOME=<workspace>/h` in `launch_env`; real run shows the variable on the running process | DONE | `rev5/logs/N-21-*.txt`, `rev5/evidence/N-21-launch-env.txt` |
| N-22 | P-04 real run | the `commit` field of every results JSON is `git rev-parse --short HEAD` of the checkout that runs xtask (`xtask/src/resource/mod.rs:180`), not the commit of the binary given with `--bin`: the real run of P-04 measured a `$BASE` build (`48df4d2a`) and its JSON says `9150aab3`; P-06 compares `$BASE` and HEAD tables | label by the binary: a `--commit <id>` flag, or the binary's own version string if it carries one; test first, then fix before P-06 | DONE | `rev5/logs/N-22-*.txt` |
| N-23 | P-05 (code reading, then the e2e red) | `overlay_first_frame` was marked when the overlay's windows were **built** (`announce()` in `render_open`), not when a window drew content: `show_immediate` makes the OS window in a creation pass that draws nothing and draws the content in a later pass. The mark's own doc says "the first pass that drew a region overlay window". So T3e (real hotkey → `overlay_first_frame`, E-09: 246.7 ms) stopped before the window creation and the first draw | test first: the e2e order test with a gap of at least 1 ms between `overlay_window_created` and `overlay_first_frame` (red: 0.2 ms); then the flag `drawn` set in the content closure | DONE | `rev5/logs/P-05-red-gap.txt`, `P-05-green-gap.txt`, `P-05-breakit-e2e.txt` |
| N-24 | P-05 gates | `cargo clippy -p sharex-desktop --features e2e --all-targets -- -D warnings` fails in `apps/desktop/tests/e2e/idle_release.rs` (5 `println!` in helper functions, lines 128, 192, 203, 212, 213; `print_stdout` is deny, tests inside a `#[test]` fn are allowed); commit `ce05673b`, not touched by P-05 | the helpers print through the test harness's own channel or carry a reasoned `#[allow]`; red first = the clippy line | DONE | rev5/REPORT.md section N-24; logs/U-12-clippy-e2e.txt (red), logs/N-24-clippy-green.txt |
| N-25 | P-05 real run | in the tray state (main window hidden) a real hotkey takes **p50 397.6 ms** (second pass 389.5) to the first overlay frame; the same binary with the main window open takes 113.0 ms. `pressed→received` is a flat 101 ms (spread 1 ms) against 0.4 ms with the window open; `done→window_created` 65.5 against 10.5 ms; `created→first_frame` 140.5 against 22.2 ms. Hypothesis (not proven): a hidden root window runs frames only on a slow cadence, so each hand-off of the capture waits for one | decide the B8 ladder rung with U-21 from these marks; before that, read eframe 0.37's handling of a hidden root viewport and show it with a `ctx.request_repaint` timing test | NOT STARTED (belongs to U-21) | `rev5/evidence/P-05-t3e-split.txt`, `P-05-t3e-split-2.txt`, `P-05-t3e-split-window-open.txt` |
| N-26 | P-07 step 1 | the harness cannot take the P-07 samples: `soak-35` runs the 35 captures and the 5 editor cycles in one session and samples only the footprint total at S0 and S0'. P-07 needs `footprint -p` categories and `vmmap -summary` at S0, after the 35 captures only, after the 5 editor cycles only and after both (three sessions), saved as files | add a phase option to `--scenario soak-35` (`captures`, `editor`, `both`) that saves the two outputs at each point; test first (red), break-it; then take the P-07 samples; still to run: `cargo xtask resource --scenario soak-35 --phase captures` | PARTIAL (code and tests done, commit `843a213c`: 6 tests red then green, 5 break-its; the real run with the sample files is queued for a quiet machine, `logs/Q-supervisor.txt`) | `REPORT.md` P-07 |
| N-27 | owner answer S5 (2026-12-19): "change test case and condition to running in quiet env only" | every `cargo xtask resource` scenario except `size` counted whatever the machine was doing; now it reads `top` for 3 s and measures only when no other process uses more than 5 % CPU (plan P-02 step 2); otherwise it prints NOT VERIFIED, the busy processes and the command, writes no file and exits with 3; `--quiet-check` only reads the machine; the CI idle-real step turns exit 3 into a warning | the quiet path of a real scenario (`quiet check ok`) needs a quiet machine; still to run: `cargo xtask resource --scenario idle-real --runs 1 --window 30` on a quiet machine | PARTIAL (code, 7 + 1 tests red then green, 8 break-its, commits `70a45c51` and `56606fef`; busy path shown on the real machine, `evidence/N-27/N-27-real-run.txt`; quiet path queued) | `QUESTIONS.md` S5 |
| N-28 | owner answer S5 | the five e2e cases that measure the app (`idle_release` ×2: footprint growth; `idle_frames` ×2: frame counts; `capture_overlay`: 150 ms latency) are `#[ignore = "quiet environment only ..."]`, so a normal run reports them as not run (never as passed); `cargo xtask e2e --quiet` runs exactly those after the quiet check, NOT VERIFIED (exit 3) otherwise; a test keeps the list and the sources equal | the quiet run of the five cases (`E2E-REPORT.md` rows); still to run: `cargo xtask e2e --quiet` on a quiet machine | PARTIAL (code, tests and the normal e2e of the three suites done, commit `0720dc6b`: 30 passed, the five measuring cases ignored; 5 break-its; the quiet run `cargo xtask e2e --quiet` is NOT VERIFIED until a quiet machine) | `QUESTIONS.md` S5 |
| N-29 | U-05 root cause | the covered main window keeps drawing; three questions are open: (1) who asks the main window for a frame every 1000 ms while an upload runs (`repaint_ms: 1000`; the progress loop asks for 100 ms), (2) why the OS occlusion report reaches the app in only 3 of 6 runs while a standalone window gets it 3 of 3, (3) whether the parked `dialog` and `toast` windows are the only visible children | find the 1000 ms requester (a repaint trace or the bridge's `repaint_ms` per pass), then repeat the covered case 5 times and count how often `occluded` is true; red first: the case itself; command: `cargo xtask e2e --quiet --suite idle_frames` | NOT STARTED (belongs to U-05 / Q-D28) | `rev5/logs/U-05-run9.txt`, `U-05-run10.txt` |
| N-30 | U-12 | `ShowOverlay{displays}` and `HideOverlay` of the card's `UiRequest` list are not in the enum, and "settings follow" stays in `Shell` (the theme needs egui) | add `ShowOverlay` and `HideOverlay` with the card that creates overlays on them (U-13 / B3), with a test that the overlay windows exist only during a capture; the theme follow stays in the UI half unless the owner wants it split; command: `cargo test -p sx-shell-core` | NOT STARTED (belongs to U-13) | `rev5/REPORT.md` section U-12 |

---

## Findings of P-01 that change the plan (R10: written here, not fixed here)

1. **Stale snapshot.** The plan says `052141c4`, branch `v6/resource`. HEAD is `58664e0a` on `rust_migrate`; `f1997a50` merged `v6/resource`. U-01, U-04, U-07, U-08 are already done or measured-and-closed in HEAD, U-02 and U-03(f) are in HEAD with open lines (above), and the plan's §4 "HEAD: NOT VERIFIED" cells now have a source: `target-verdict/README.md` (commit `482e40c0`, one display, empty `HOME`).
2. **Decision numbers collide.** V6 §9 D13 = emoji table, V6 §9 D14 = execution mode; `handoffs/E-20.md` §6 reuses "D14" for the L5 floor (options A/B/C); `handoffs/E-22.md` uses "D15" for the FFmpeg lookup; this plan's D14 = execution mode and D15 = T3e 250/200 ms. Part-A and `QUESTIONS.md` rows name the source file whenever a D-number is quoted.
3. **Tools and raw evidence are gone.** `~/sharex-v6-tools` and `~/sharex-v6-target` do not exist; the verdict's per-run files were deleted with the worktree (`target-verdict/README.md` §6). P-02 rebuilds the five TOOLS from V6 Appendix D.
4. **Machine is not quiet.** At P-01 time `ps` showed Finder at 80 % CPU and WindowServer at 26 % (SP-4). No number is taken before P-02's quiet check.
5. **Rows closed without a quoted owner answer.** E-24 (a) is quoted from a commit message; E-20's floor question, the +1.3 MB allocator (E-14) and "D13 kept" have the owner's words only in `target-verdict/README.md` or in no repo file. `QUESTIONS.md` §C asks to confirm them (R11: the owner's words are quoted).
