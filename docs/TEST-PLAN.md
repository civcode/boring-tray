# Validation and reliability plan

Status: proposed tests; none executed. Real Windows acceptance is required before stable release.

## Automated coverage

Use isolated temporary directories and a fake backend executable for controller/process tests. Tests must not use a developer's real SSH config, open their tunnels, or kill existing daemons.

| ID | Scenario | Expected result |
|---|---|---|
| A01 | Known list-output fixtures, grouped/ungrouped, empty list, Unicode, ANSI and redirected output | Correct state; unknown format fails closed |
| A02 | Glob metacharacters, option-like names, spaces, duplicate names | Exactly intended target or explicit rejection |
| A03 | Missing executable, incompatible version, malformed config | Actionable diagnostic; no crash or unintended changes |
| A04 | Failed commands, nonzero exits, hung child, oversized output | Bounded memory and deadline; refresh ambiguous state |
| A05 | Repeated refresh/toggle and slow backend | Coalesced refresh, serialized mutations, bounded queue |
| A06 | Backend reports stale/unknown state | No unsafe automatic toggle or false connected claim |
| A07 | Executable path with spaces; untrusted names | No shell execution or argument injection |
| A08 | Log/output volume and sensitive input | Bounded retention; secrets redacted |
| A09 | Config editing/migration when implemented | Backups, no lost unknown keys/comments, no silent overwrite |
| A10 | Formatting, linting, locked dependencies and optimized build | Pass on supported compiler target |

Capture real output fixtures from the pinned Windows backend and record the backend version. Never fabricate a CLI JSON API.

## Interactive Windows tests

Use Windows 10 and Windows 11 x64, normal user privileges, a controlled SSH server and disposable keys. Record OS version/build, backend version, frontend commit and hardware. Use loopback test endpoints. Where a mode is unsupported by upstream, record the limitation rather than labeling it passed.

| ID | Procedure | Acceptance |
|---|---|---|
| W01 | Extract portable ZIP on clean machine | Runs without compiler, installer, admin or extra GUI runtime |
| W02 | Start twice; open/hide management window; keyboard navigate tray menu | One instance; native, responsive, accessible UI |
| W03 | Open/close one tunnel; use CLI externally | Status converges to backend truth; other tunnels unaffected |
| W04 | Open/close group and all; cancel confirmation | Correct scope; no action on cancellation |
| W05 | Verify local, remote and SOCKS forwarding via real test traffic | Correct data flow and binding; record tested modes |
| W06 | Test SSH config aliases, agent, key files, encrypted keys and unknown/changed host keys | No credential leaks or insecure bypass; known limitations explicit |
| W07 | Disconnect/reconnect network; change VPN; sleep and resume | UI responsive; backend reconnects where supported; no duplicate tunnels |
| W08 | Occupy local port; stop server; kill test daemon | Clear error or stale state; recovery without runaway retries |
| W09 | Restart Explorer in test session | Tray icon restored once |
| W10 | Exit/restart GUI while tunnels open; close tunnels explicitly | Backend independence verified; no accidental close or orphan CLI children |
| W11 | Edit config externally; invalid/missing config; path override | Safe refresh and diagnostic; no destructive write |
| W12 | Repeated menu, window and GUI start/exit cycles | No leaked handles, icons, menus, processes or threads |
| W13 | High DPI, long names, non-ASCII paths, locked session | Usable layout and predictable behavior |
| W14 | GUI launched from unrelated working directory | Correct backend executable resolution |
| W15 | Check ZIP checksum, version metadata and notices | All package contents and provenance match |

## Memory and CPU soak

The motivating failure was an observed 2 GB RAM footprint in a different tray app; its cause is unknown. Test Boring Tray and boring separately.

1. Record a 5-minute post-startup baseline with a fixed set of tunnels. Record process IDs, working set, private bytes, handle count, thread count and CPU time for the frontend and backend (including daemon and transient CLI processes).
2. Sample every 60 seconds for 24 hours, then repeat for 72 hours before stable release. Include idle, typical traffic and a separate high-traffic run; do not compare unrelated workloads.
3. Exercise at least 100 menu opens, 100 toggle cycles and multiple network/standby interruptions in a controlled environment. Check transient processes disappear; do not generate runaway background work.
4. Calculate CPU utilization from CPU-time deltas divided by wall time and logical processor count. Plot private bytes/working set and handles over time; consider allocator caching and OS working-set trimming. Record any reproducible rising trend.
5. Compare against the specification targets: frontend idle working set <10 MiB, mean idle CPU <0.1% of total machine CPU, proposed private-byte growth <=5 MiB after warm-up over 24 h with no sustained upward trend. Treat thresholds as engineering targets; justify and document deviations. No unbounded growth or repeatable resource leak is acceptable.

Illustrative manual snapshot, not an automated soak harness:

```powershell
Get-Process -Name boring-tray,boring -ErrorAction SilentlyContinue |
    Select-Object Id, ProcessName, CPU, WorkingSet64, PrivateMemorySize64,
        HandleCount, @{Name='Threads';Expression={$_.Threads.Count}}
```

Identify daemon process names and transient children of the pinned backend during the contract spike; this command may not capture every backend process. Report totals separately and avoid attributing backend memory to the frontend.

## Release gate

- All automated tests pass.
- Mandatory interactive tests pass on reference Windows machines; supported forwarding and authentication capabilities documented.
- Resource soak completed and reviewed, with test evidence attached to release notes or tracked results.
- Clean machine launch, ZIP checksum, licensing and dependency provenance verified.
- Known non-blocking limitations disclosed. No stable release with an unresolved security flaw, unsafe tunnel selection or reproducible resource leak.

Record date, test ID, environment, commit/version, expected/observed result, pass/fail/not tested, evidence and issue link. Never report planned checks as completed.

See [specification](SPECIFICATION.md) and [build and release](BUILD-RELEASE.md).
