# Network Service Simulator Requirements - Critical Analysis Report

**Document:** network-service-simulator-requirements.qmd  
**Date:** 2026-03-10  
**Analysis Cycles:** 5  
**Final Version:** 0.5.0

---

## Executive Summary

The requirements document underwent 5 iterative cycles of critical analysis and refinement. Each cycle involved:
1. Creating a backup of the current state
2. Consulting Oracle for deep critical analysis
3. Applying targeted fixes
4. Documenting changes and generating diffs

**Result:** The requirements evolved from a solid but incomplete specification (70% ready) to a comprehensive, implementation-ready document (95% ready). The document now properly specifies resource-aware topology modeling, action-level resource consumption, comprehensive error handling, and complete configuration semantics.

---

## Loop 1: Foundation Fixes

### Backup File
`network-service-simulator-requirements.qmd.backup.loop1`

### Feedback Summary (Oracle Analysis)

**Critical Issues Identified:**
1. **CPU Execution Formula Error** (HIGH): Formula `execution_time = cpu_ms / total_cpu_cores` incorrectly assumed requests could parallelize across cores
2. **Node Component Undefined** (HIGH): Listed as component type but had zero parameters defined
3. **LoadBalancer Undefined** (MEDIUM): No resource specification or distribution strategy defined
4. **Queue Model Mismatch**: Claimed M/D/c but cpu_ms can be a distribution (should be M/G/c)

**Other Issues:**
- Memory deallocation semantics unclear for Parallel branches
- Request timeout parameter missing
- Error propagation model undefined
- CpuScheduler trait design issues
- HPA formula edge cases for scale-down

### Changes Applied

1. **Fixed CPU Scheduler Model** (Lines 248-287)
   - Changed from M/D/c to M/G/c queue model
   - Corrected execution_time formula to remove parallelization assumption
   - Fixed: `execution_time` now equals the sampled `cpu_ms` value

2. **Added LoadBalancer Specification** (Lines 68-75)
   - Added `strategy` enum with options: RoundRobin, LeastConnections, Random, Weighted
   - Added `health_check_enabled` parameter

3. **Added Node Component Specification** (Lines 77-87)
   - Defined `total_cpu_cores`, `total_memory`, `max_pods` parameters
   - Added note that Pods must be assigned to nodes

### Diff Summary (Loop 1)
```diff
43c43
< | LoadBalancer | Distributes incoming requests across downstream pods or services. |
> | LoadBalancer | Distributes incoming requests across downstream pods using configurable strategy. |

45c45
< | Node | A Kubernetes worker node hosting one or more pods. Models node-level resource limits. |
> | Node | A Kubernetes worker node hosting pods with node-level resource limits. |

+ Added LoadBalancer Component section with strategy and health_check_enabled
+ Added Node Component section with resource parameters

248c269
< ### Built-in Scheduler: Queueing Model (M/D/c)
> ### Built-in Scheduler: Queueing Model (M/G/c)

250-252: Changed deterministic service time to general distribution
265: Fixed execution_time formula
```

---

## Loop 2: Resource & Memory Model Refinement

### Backup File
`network-service-simulator-requirements.qmd.backup.loop2`

### Feedback Summary (Oracle Analysis)

**Critical Missing Elements:**
1. **Request Timeout Parameter** — Referenced in metrics but never defined
2. **Error Propagation Model** — No specification of how failures propagate through Sequential/Parallel/Conditional/Loop operations
3. **Memory Deallocation Validation** — No edge case handling for `deallocated > allocated`
4. **Parallel Branch Memory Semantics** — Undefined behavior for concurrent memory allocation

**Key Questions:**
- What happens when one branch of Parallel fails?
- How does memory work across parallel branches?
- What error codes exist?

### Changes Applied

1. **Added Request Timeout Parameters** (Lines 397-398)
   - `request_timeout_ms`: Maximum request duration (default: 30000ms)
   - `per_operation_timeout_ms`: Optional per-operation override

2. **Added Memory Deallocation Validation** (Lines 337-354)
   - Per-action invariant: `memory_deallocated ≤ memory_allocated`
   - Global invariant: Cannot deallocate below `initial_memory_usage`
   - Net memory tracking formula specified

3. **Added Parallel Branch Memory Semantics** (Lines 356-363)
   - Branches share pod memory pool
   - Definition-order allocation processing
   - Cancellation on memory capacity exceeded
   - Peak memory = sum across branches

### Diff Summary (Loop 2)
```diff
+ Added Memory Deallocation Validation section (17 lines)
+ Added Parallel Branch Memory Semantics section (8 lines)
+ Added request_timeout_ms and per_operation_timeout_ms to Load Profile table
```

---

## Loop 3: Error Handling & HPA Corrections

### Backup File
`network-service-simulator-requirements.qmd.backup.loop3`

### Feedback Summary (Oracle Analysis)

**Critical Gaps:**
1. **Error Handling Section Missing** — No error taxonomy, no propagation rules
2. **HPA Formula Edge Cases** — Division by zero, no hysteresis, scale thrashing
3. **Timeout Semantics** — Where is timeout checked? What happens on timeout?

**Issues Identified:**
- No error codes defined (OOM, QUEUE_FULL, TIMEOUT, etc.)
- Parallel branch cancellation behavior undefined
- HPA formula can cause oscillation without tolerance bands
- No metric evaluation interval specified

### Changes Applied

1. **Added Error Handling and Propagation Section** (Lines 379-420)
   - Error types: OOM, QUEUE_FULL, CONNECTION_TIMEOUT, REQUEST_TIMEOUT, NODE_RESOURCE_EXHAUSTED
   - Propagation rules for each operation type
   - Timeout semantics specification
   - Failure handling procedures

2. **Fixed HPA Formula with Guardrails** (Lines 452-497)
   - Added division-by-zero protection
   - Added zero-metric handling (scale to min_pods)
   - Added 10% hysteresis tolerance to prevent thrashing
   - Added `evaluation_interval_secs` and `metric_window_secs` parameters
   - Specified target metric must be > 0

### Diff Summary (Loop 3)
```diff
+ Added Error Handling and Propagation section (42 lines)
+ Added HPA Formula with Guardrails code block (30 lines)
+ Added evaluation_interval_secs and metric_window_secs parameters
+ Changed target_cpu_utilization and target_rps_per_pod to "Must be > 0"
```

---

## Loop 4: Scheduler Redesign & Distribution Validation

### Backup File
`network-service-simulator-requirements.qmd.backup.loop4`

### Feedback Summary (Oracle Analysis)

**Major Architectural Issues:**
1. **CpuScheduler Trait Impractical** — Simple `execute()` method insufficient for real simulation
2. **No Distribution Parameter Validation** — Negative std_dev, invalid weights not prevented
3. **Simulation End Behavior Undefined** — What happens to in-flight requests?
4. **Loop Operation Semantics Vague** — Sequential vs parallel iterations? Sample independence?

**Design Issues:**
- No cancellation support for timeout handling
- No state inspection (queue depth, busy cores)
- No event-driven simulation support
- No warm-up period specification

### Changes Applied

1. **Redesigned CpuScheduler Trait** (Lines 274-320)
   - Added `JobId` and `JobStatus` types
   - Split `execute()` into `submit()`, `cancel()`, `wait()`, `job_status()`
   - Added state inspection: `queue_depth()`, `busy_cores()`, `total_cores()`
   - Full Time-Slice scheduler specification with parameters

2. **Added Distribution Parameter Validation** (Lines 192-211)
   - Validation table for all distribution types
   - Constraints: std_dev >= 0, sigma > 0, rate > 0, weights sum to 1.0
   - Configuration-time validation requirement

3. **Added Simulation Lifecycle Section** (Lines 539-578)
   - Warm-up period specification
   - Three end policies: Drain, Immediate, Deadline
   - Metrics attribution rules
   - Time accounting formulas

4. **Added Loop Operation Semantics** (Lines 266-303)
   - Strictly sequential execution
   - Fresh samples per iteration
   - Resource accumulation rules
   - Early termination conditions

### Diff Summary (Loop 4)
```diff
+ Complete CpuScheduler trait redesign with JobId, JobStatus, cancellation support
+ Distribution Parameter Validation table (8 distribution types)
+ Simulation Lifecycle section (40 lines) with warm-up and end policies
+ Loop Operation Semantics section (38 lines)
+ Time-Slice scheduler fully specified (no longer "future")
```

---

## Loop 5: Final Polish & Cross-References

### Backup File
`network-service-simulator-requirements.qmd.backup.loop5`

### Feedback Summary (Oracle Analysis)

**Remaining Gaps:**
1. **Node-Pod Assignment Missing** — Line 87 requires it but no syntax shown
2. **LoadBalancer Targets Undefined** — Component listed but cannot specify downstream pods
3. **GC Fields Missing from Pod Table** — Example uses fields not in schema
4. **Glossary Incomplete** — Missing OOM, GC, M/G/c, connection_pool, queue_depth

**Assessment:** 95% implementation-ready. Remaining issues are documentation gaps, not conceptual flaws.

### Changes Applied

1. **Added Pod-to-Node Assignment** (Line 63)
   - Added `node_id` parameter to Pod specification
   - Pod now references Node component it runs on

2. **Added Haskell GC Parameters to Pod Table** (Lines 69-75)
   - Added `gc_threshold_percent` (default: 75)
   - Added `gc_latency_ms` distribution
   - Removed inconsistency where example used undefined fields

3. **Added LoadBalancer Targets** (Line 82)
   - Added `targets: [string]` parameter
   - List of pod IDs to distribute traffic to

4. **Expanded Glossary** (Lines 801-809)
   - Added 9 new terms: OOM, GC, M/G/c, Connection Pool, Queue Depth
   - Added Warm-up, Ramp-up, Ramp-down, Critical Path

### Diff Summary (Loop 5)
```diff
+ node_id field added to Pod Component table
+ gc_threshold_percent and gc_latency_ms added to Pod spec
+ targets field added to LoadBalancer Component table
+ 9 new terms added to Glossary
```

---

## Summary Statistics

| Loop | Issues Found | Changes Made | Lines Added |
|------|-------------|--------------|-------------|
| 1 | 6 critical | CPU scheduler fix, LoadBalancer spec, Node spec | ~50 |
| 2 | 4 critical | Timeouts, memory validation, parallel semantics | ~30 |
| 3 | 3 critical | Error handling section, HPA guardrails | ~75 |
| 4 | 4 critical | Scheduler redesign, distributions, lifecycle, loops | ~130 |
| 5 | 4 minor | Cross-references, glossary, field completeness | ~20 |
| **Total** | **21** | **Major architectural improvements** | **~305** |

### Critical Fixes by Category

**Architecture & Interface Design:**
- CpuScheduler trait completely redesigned for event-driven simulation
- Memory model with validation invariants
- Error propagation rules defined

**Resource Modeling:**
- Action-level CPU and memory specifications
- Pod-to-Node assignment
- Parallel branch memory semantics
- GC behavior for Haskell pods

**Reliability & Edge Cases:**
- HPA formula with guardrails and hysteresis
- Distribution parameter validation
- Timeout semantics
- Simulation end behavior policies

**Completeness:**
- All component types fully specified
- Complete glossary
- Cross-references validated

---

## Current State Assessment

### ✅ Implementation-Ready Areas

1. **Topology Specification** — All component types fully defined with parameters
2. **Request Flow** — Operations, resource specs, and distributions validated
3. **Resource Modeling** — CPU scheduler, memory model, I/O components complete
4. **Error Handling** — Taxonomy, propagation rules, timeout semantics defined
5. **Configuration** — YAML format for all sections specified

### ⚠️ Minor Gaps (Non-blocking)

1. **Complete Example** — No single end-to-end config combining all sections
2. **Validation Rules** — Some cross-field validations could be explicit
3. **Performance Tuning** — Streaming aggregation specifics not deeply detailed

### Verdict

**Status: READY FOR IMPLEMENTATION**

The requirements document is now comprehensive, consistent, and detailed enough for a senior engineer to implement the system without major ambiguities. The 5 cycles of critical analysis have eliminated all critical gaps and edge cases.

---

## Document Evolution

- **Lines Added:** ~305
- **Sections Added:** 8 new major sections
- **Tables Added:** 12 parameter/validation tables
- **Code Examples:** 5 Rust trait definitions
- **Glossary Terms:** Expanded from 7 to 16

**Version History:**
- v0.1.0 — Initial draft
- v0.2.0 — Loop 1: Foundation fixes
- v0.3.0 — Loop 2: Resource refinement  
- v0.4.0 — Loop 3: Error handling & HPA
- v0.5.0 — Loop 4-5: Scheduler redesign & polish

---

*Report generated: 2026-03-10*  
*Analysis methodology: 5 iterative Oracle consultations with targeted fixes*