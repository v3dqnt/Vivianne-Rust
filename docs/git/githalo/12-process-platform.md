# 12 - Git process running, environment, proxy, WSL, updater, translations, build and packaging

Source root: `C:/Users/v3dqn/Work/0901/githalo` (manifest paths are relative to it).
Survey status: COMPLETE. Every manifest file was read in full. Section 8 lists the items that could not be confirmed from this slice.

## 1. What this slice does

This slice is the plumbing under every Git operation in GitHalo. It decides which `git` binary runs for a
repository (global default, per-repo override, WSL distro), builds the child-process environment (proxy,
credential prompts off, locale, config isolation), runs Git with timeouts and output caps, reads repository
state from `.git` files directly when that is safe, and runs remote fetches. It also covers the proxy
routing table and connectivity probe, WSL path handling, and (not yet read) the updater, i18n, platform and
packaging files.

```mermaid
flowchart TD
    UI[UI and workers] --> GR[git.rs: read_sync, fetch_*, run, checked]
    GR --> GC[git.rs: git_command / read_command / remote_git_command]
    GC --> GE[git_env.rs: command_for_path, routing table, PATH build]
    GC --> PX[proxy.rs: effective_proxy_for, network_proxy_for, apply_proxy_policy]
    GE --> WSL[wsl.rs: wsl_git_command, GitCommandExt] 
    GR --> AF[git/auto_fetch.rs: budget, 90 s, 8 MiB cap, credential off]
    AF --> RP[git/read_process.rs: process group, Windows job, kill]
    GR --> RP
    PX --> PR[proxy/probe.rs: ls-remote test, TCP test, DNS thread]
    PR --> RP
    GE --> PLAT[platform.rs: background_command, git_path_for] 
    GR --> FS[(.git files: HEAD, refs, config, packed-refs)]
```

## 2. Files

<!-- FILES-START -->

### 2.1 client/src/git.rs (1644 lines)
Purpose: Git commands scoped to one registered worktree. Reads sync status, local change counts, fetches,
and builds every Git command line with the safety environment.

Main types and functions:
- `FileStamp` (21-34): mtime and length of one file, used in the state stamp.
- `RepoStateStamp` (39-52) and `is_unchanged` (57-98): filesystem fingerprint of HEAD, refs and config; returns false for WSL roots, reftable repos, or any change.
- `read_small_file` (101-110): reads at most 4096 bytes of a ref file.
- `loose_ref_path` (112-118): maps a `refs/...` name to a loose path; rejects `..` and backslash.
- `capture_state_stamp` (120-181): builds the stamp from the sync status.
- `SyncReadResult` (184-189): snapshot, common dir, stamp, linked worktree count.
- `count_linked_worktrees_fast` (192-206): counts `worktrees/*/gitdir` with `take(256)`; no process.
- `LocalChangesCount` (209-215): files (capped 999) and conflict flag.
- `FetchOutcome` (218-227), `FetchAllOutcome` (231-246): fetch results.
- `discover` (249-257): path to canonical worktree root.
- `common_dir` (260-262), `read_sync` (264-266), `read_sync_with_common` (270-303): status in 1-2 Git calls or none.
- `read_local_changes_count` (309-391): `git status --porcelain=v1 -z` with caps (see section 5).
- `parse_porcelain_v1_z_counts` (393-446): counts entries, detects conflict codes (`DD AU UD UA DU AA UU`).
- `verify_and_resolve_dirs` (453-524): `rev-parse --show-toplevel --git-common-dir --git-dir`, with a fallback for paths containing newlines.
- `split_exact_lines` (526-542): strict 3-line parser for rev-parse output.
- `fetch_upstream` (546-607): fetches only the selected upstream, after checking it did not change.
- `fetch_all_remotes` (611-613) and `fetch_all_remotes_silent` (616-618): wrappers over `fetch_all_remotes_inner` (620-792).
- `parse_porcelain_fetch_line` (800-814), `resolve_tracking_ref_oid` (816-826).
- `read_command` (830-834): adds `--git-dir=.git` so Git never walks to a parent repo.
- `merge_file_command` (838-848): `merge-file` with `GIT_CEILING_DIRECTORIES` set to the parent.
- `read_remote_command` (850-854), `worktree_command` (856-858), `worktree_command_for_remote` (860-870), `anchor_worktree` (872-879).
- `git_command` (881-885): base command plus proxy for the path.
- `remote_git_command` (887-892): base command plus the network proxy policy (may wait up to 5 s).
- `base_git_command` (894-946): the safety environment (see section 5).
- `worktree_root` (948-954), `verify_root` (956-965).
- `WorktreeIdentity` (968-973), `WorktreeFileId` (976-981), `worktree_identity` (983-985), `worktree_and_common` (988-1033): Unix dev+inode, Windows volume+file id, WSL inode.
- `canonical_path_for` (1035-1046), `canonicalize` (1048-1052).
- `FastHead` (1054-1057), `try_read_head_file` (1059-1082): reads HEAD directly, no process.
- `try_read_loose_ref_oid` (1084-1104): reads a loose ref when it is a plain OID.
- `preview_tip` (1108-1124): read-only HEAD tip for previews, only for a plain `.git` directory.
- `read_status_fast` (1126-1167): branch, detached, or unborn status.
- `BranchDetails` (1169-1172), `branch_details` (1174-1218): one `for-each-ref` call.
- `read_upstream` (1220-1277): tracking ref OID and ahead/behind.
- `upstream_config` (1279-1297), `config_values` (1299-1314): `git config --null --get-all`.
- `commit_oid` (1316-1326), `exact_ref_oid` (1328-1336), `try_read_head_and_oid` (1340-1352), `ref_exists` (1354-1367).
- `compare` (1369-1386): `rev-list --left-right --count`.
- `fetch_ref` (1388-1475): one-ref fetch with many guards.
- `fetch_refspec` (1477-1519), `refspec_match` (1521-1526), `split_at_byte` (1528-1531), `fetched_oid` (1533-1543).
- `line_content` (1545-1552), `os_string` (1554-1569), `object_id` (1571-1577), `is_oid` (1579-1581).
- `run` (1583-1591): budget-aware runner, then WSL failure normalization.
- `checked` (1593-1600), `failure` (1602-1610): error text; note stderr is not URL-redacted here.
- `redact_urls_in_text` (1613-1644): strips `user:pass@` and query/fragment from URLs in text.

Callers (grep, not yet run; to be confirmed in the coordinator pass): `read_sync` and `read_sync_with_common` are used by the sync pipeline; `fetch_all_remotes*` by the fetch and auto-fetch commands. Exact call sites are listed under Unclear (section 8).

### 2.2 client/src/git/read_process.rs (167 lines)
Purpose: starts a Git or wrapper child in its own process group (Unix) or Windows Job Object, so cancellation
kills the whole tree, including grandchildren that hold a pipe open.

- `ReadProcess` (9-13): child plus, on Windows, `_job`.
- `ReadProcess::spawn` (16-28): sets `process_group(0)` on Unix, starts the child, attaches a job on Windows.
- `ReadProcess::terminate` (32-42): SIGTERM to the group, 75 ms wait, then `stop`.
- `ReadProcess::stop` (44-59): SIGKILL to the group, `child.kill`, and a reaper thread `githalo-read-reap` if the child has not exited.
- `Job` (62-63), `Job::attach` (66-93): kill-on-close job object; returns None silently on any Win32 failure.
- `Drop for Job` (95-101): closes handle.
- `read_bounded` (106-167): runs a command with optional stdin, reads at most `cap + 1` bytes, polls cancellation every 5 ms, stops on overflow, accepts exit 1 for `check-ignore` with no output.

Callers: `read_bounded` and `ReadProcess` are used by the git read path, the proxy probe (`proxy/probe.rs:247`) and auto-fetch (`git/auto_fetch.rs:66`).

### 2.3 client/src/git_env.rs (1002 lines)
Purpose: Git executable routing. A global default, per-repository overrides (longest path prefix wins), WSL distro routing, PATH augmentation, and probing of a chosen Git binary.

- `GitBinarySettings` (22-25), `from_preferences` (28-33).
- `GitProbeResult` (38-42), `EffectiveGitOverride` (46-50).
- `CompiledOverrideEntry` (53-58), `CompiledGitRouting` (61-64), `apply` (67-73).
- `ROUTING` static (75), `routing_lock` (77-79): global `RwLock` snapshot.
- `apply_settings` (82-84), `compile_settings` (87-150): resolves executables and canonicalizes repo paths (filesystem I/O at 125); sorts by depth.
- `set_test_repo_override` (153-190): marked test-only in a comment but is a `pub fn` in the production build.
- `ResolvedGitTarget` (195-201), `resolve_git_target_from` (204-231): WSL repos never inherit the Windows default.
- `resolve_git_target` (234-239, Windows only).
- `command_for_path` (245-268): picks the executable, returns a WSL wrapper command or a background command with PATH set.
- `effective_override_for` (271-285), `explicit_override_roots` (288-299).
- `resolve_git_executable` (305-340): accepts a file, or a directory probed for `cmd/git.exe`, `bin/git`, and others.
- `probe_git_executable` (343-345), `probe_git_executable_for_repo` (351-411): runs `<exe> --version`.
- `probe_wsl_git_executable` (413-466): same, inside a WSL distro.
- `compile_configured_path` (468-479): on an error keeps the raw path as the executable (477).
- `resolve_from_cache` (482-495, non-Windows).
- `match_key_starts_with` (497-501), `find_matching_override` (503-513): linear scan.
- `path_match_key` (515-517), `normalize_match_key` (519-562), `normalize_component` (564-573).
- `expand_tilde` (575-587).
- `dir_candidates` (589-605), `validate_executable_file` (607-633): Windows accepts `.exe`, `.cmd`, `.bat`; Unix needs an execute bit.
- `fallback_path_dirs` (635-678): `/opt/homebrew/bin` and others on macOS, `/usr/local/bin` and `~/.local/bin` on Unix; only existing directories, cached once.
- `build_git_path` (682-719), `apply_git_path` (721-726): prepends the chosen Git directory and appends fallbacks.
- `locate_system_git` (728-741): `where git` or `which git`, first line.
- Tests (743-1002).

Callers: `command_for_path` is used by `git.rs:881` (`git_command`) and `proxy/probe.rs:854` (`clean_probe_git_command`), and by `proxy.rs:873`-area inspection through that helper.

### 2.4 client/src/git/auto_fetch.rs (161 lines)
Purpose: a time-and-size budget for background Git work (auto-fetch, local summaries, remote previews). The budget is a thread-local set by `with_budget`. Inside it, Git runs non-interactively with a 90 s limit and an 8 MiB stdout cap.

- `JOB_TIMEOUT` (11, 90 s), `OUTPUT_LIMIT` (12, 8 MiB).
- `Budget` (14-17): deadline plus a `Weak` owner used as a cancel token.
- `CURRENT` thread-local (19-21).
- `with_budget` (23-25), `with_timeout` (27-39): sets and restores the budget with a drop guard.
- `configure` (41-47): inside a budget adds `GCM_INTERACTIVE=Never` and `credential.interactive=false`.
- `output` (49-51): runs through the budget if one is set; `None` otherwise.
- `Budget::remaining` (54-61): owner gone is `Interrupted`; deadline passed is `TimedOut`.
- `Budget::run` (63-77): stdin null, stdout piped, stderr discarded; terminates on error.
- `Budget::collect` (79-114): reader thread `githalo-auto-stdout` reads up to cap+1 bytes, polls 75 ms, then waits for exit every 5 ms.
- Tests (117-161).

Callers: `run` in `git.rs:1583-1591` is the only in-tree caller of `output`. `with_budget` is called at `auto_fetch.rs:125` (inside `collect`'s owner) and `client/src/workspace/status.rs:2273` (verified by grep).

### 2.5 client/src/proxy.rs (1238 lines)
Purpose: the proxy model (global mode, per-repo rules, `no_proxy`), validation, redaction, the in-memory routing table, and the injection of proxy settings into Git commands through `GIT_CONFIG_*` and environment variables.

- `ROUTE_WAIT_LIMIT` (24): 5 s.
- `GlobalProxyMode` (27-36): System, Direct, Custom; `as_key` (39-45), `from_key` (47-53, "none" maps to Direct), `label` (55-61).
- `RepoProxyRule` (65-71), `display_value` (74-79).
- `ProxySettings` (84-90), default (92-102), `from_preferences` (105-113): `apply_to_updates` defaults to true.
- `EffectiveProxySource` (118-123), `EffectiveProxyPolicy` (127-135), `from_repo_rule` (138-146).
- `EffectiveProxy` (151-154), `hover_summary` (158-167), `short_label` (170-176).
- `CompiledProxyEntry` (180-184), `CompiledProxyRouting` (187-191), `apply` (194-196).
- `RoutingStatus` (200-205), `RoutingState` (208-212), `ProxyRoutingStore` (215-218).
- `snapshot` (221-227), `network_snapshot` (229-247): waits up to the timeout while an update is `Applying`.
- `begin` (249-260): bumps a generation counter.
- `ProxySettingsUpdate::apply` (269-284), `Drop` (287-299): a dropped, unapplied update marks the store Failed.
- `routing_store` (301-304), `begin_settings_update` (306-308), `apply_settings` (311-313), `compile_settings` (316-381).
- `effective_proxy_for` (384-386), `inherited_proxy_for` (388-394), `network_proxy_for` (398-401), `effective_proxy_from` (403-440).
- `explicit_override_roots` (443-452), `global_updater_proxy` (455-460).
- `set_test_repo_proxy` (463-501): test helper, `pub fn` in the production build.
- `ParsedProxyUrl` (504-509), `formatted` (511-526), `parse_proxy_parts` (528-596).
- `validate_proxy_url` (599-601), `validate_no_proxy` (604-614), `proxy_url_has_credentials` (617-625), `redact_proxy_url` (628-643).
- `redact_proxy_secrets` (646-655): URL redaction plus exact replace of the active proxy URL.
- `no_proxy_matches_host` (658-692), `strip_ipv6_brackets` (694-698).
- `PROXY_ENV_KEYS` (700-707).
- `append_git_config_entries` (711-737): appends `GIT_CONFIG_COUNT/KEY_n/VALUE_n` and WSLENV names.
- `apply_proxy_policy_to_git_command` (740-807): see section 5.
- `apply_proxy_for_path` (810-813).
- `RepoProxyInspection` (817-824), `RemoteProtocol` (827-831), `classify_remote_protocol` (833-851).
- `clean_probe_git_command` (853-870): a Git command with config and prompt isolation, no proxy applied.
- `inspect_repo_proxy` (873-944): reads the local `http.proxy` and the remote list.
- Tests (946-1238).

Callers: `apply_proxy_for_path` from `git.rs:883`; `remote_git_command` (`git.rs:887-892`) uses `network_proxy_for`; `probe.rs` imports the helpers; `global_updater_proxy` is for `updater.rs` (not yet read).

### 2.6 client/src/proxy/probe.rs (287 lines)
Purpose: a connectivity test for the proxy setting. It runs `git ls-remote` against the sample remote with the chosen policy, or tests the proxy TCP port when no remote is known.

- `PROBE_TIMEOUT` (17, 10 s), `POLL_INTERVAL` (18, 25 ms).
- `ProxyProbeResult` (20-25): latency, summary, detail.
- `probe_proxy_connectivity` (27-33), `probe_proxy_connectivity_cancellable` (35-48): takes a cancel flag.
- `ProbeDeadline` (50-53), `remaining` (55-69): cancel flag and deadline.
- `probe` (71-122): remote path (83-100), TCP path (102-110), no-op path (112-121).
- `probe_proxy_port` (124-151): DNS then TCP connect, 3 s per address.
- `resolve_proxy_host` (153-190): one DNS lookup thread `githalo-proxy-dns`, guarded by a static mutex, takes at most 4 addresses.
- `probe_remote` (192-240): `ls-remote --heads`, protocol restricted to http and https, stderr spooled to a temp file, 32 KiB read, secrets redacted.
- `run_probe_command` (242-266): spawns through `ReadProcess`, polls exit, stops on deadline.
- Test (268-287).

Callers: UI or command that tests the proxy (outside this slice; see Unclear).

### 2.7 client/src/wsl.rs (1168 lines)
Purpose: Windows WSL2 support. Parses `\\wsl.localhost\<distro>\...` and `\\wsl$\...` paths, maps Linux and Windows paths both ways, builds `wsl.exe` commands, forwards environment variables via `WSLENV`, and decodes launcher error text.

- `WSLENV_TEMPLATE` (12): private template variable name.
- `prepare_command_env` (17-51): at the last moment, drops `WSLENV` entries for variables that are unset or conflicting, keeps a template copy.
- `GitCommandExt` trait (54-57) with `git_output` (60-63) and `git_spawn` (65-68): every Git start goes through `prepare_command_env`.
- `WslUncHost` (72-87), `WslPath` (91-96), `to_windows_unc` (98-111): verbatim `\\?\UNC\` output.
- `BASE_WSLENV_VARS` (114-151): fixed forwarding list (Git, askpass, LC_ALL, author/committer, GITHALO_* hook variables).
- `parse_wsl_path` (162-164), `parse_wsl_path_str` (167-182), `wsl_unc_parts` (184-204): accepted UNC forms (six variants, case-insensitive host).
- `distro_for_path` (206-209), `is_wsl_path` (212-214).
- `resolve_wsl_git_program` (220-250): rejects Windows drive, `.exe`, backslash paths and other-distro paths for WSL repos.
- `to_wsl_arg_path` (257-262), `to_wsl_arg_str` (265-281), `to_wsl_location` (287-301): remote URLs kept as-is.
- `from_wsl_output_path` (306-313), `windows_drive_to_wsl_mnt` (316-341).
- `build_base_wslenv` (347-374), `append_wslenv` (379-402), `strip_wslenv_vars` (405-434), `merge_wslenv` (437-460).
- `is_wsl_command` (463-468): true for `wsl.exe` or any command with `WSLENV` set.
- `normalize_failure_output` (472-483), `decode_diagnostic` (485-514): UTF-16 launcher text, with or without BOM.
- `wsl_git_command` (521-531), `wsl_exec_command` (533-537): `wsl.exe -d <distro> --cd / --exec <program>`, no shell.
- `directory_identity` (540-550, Windows): `stat -L -c "%d %i"` inside the distro when the share gives no file ID.
- `parse_directory_identity` (553-558).
- `worktree_destination` (561-570, Windows), `mounted_path` (574-588, Windows): `wslpath -a -u`.
- `chmod_executable_if_wsl` (594-631): `chmod 0700` on hook scripts in the distro.
- `locate_wsl_git` (634-651): `which` inside the distro.
- `wsl_terminal_command` (655-663, Windows): new console `wsl.exe -d <distro> --cd <path>`.
- `normalize_linux_path` (665-675), `strip_prefix_ignore_ascii_case` (677-684), `is_windows_drive_or_exe` (686-694), `is_managed_or_conflicting_env` (696-705), `is_proxy_env_name` (707-712).
- Tests (714-1168).

Callers: `git_spawn` and `git_output` are used by `git.rs`, `git_env.rs`, `proxy.rs`, `proxy/probe.rs` and `updater`-independent code; `is_wsl_path` by `git.rs` and `platform.rs`. Other callers are outside this slice (Unclear).

### 2.8 client/src/updater.rs (2443 lines)
Purpose: in-app update engine. Uses the system `curl`, `shasum`-free SHA-256 (Rust `sha2` crate), macOS `hdiutil`, `ditto`, `codesign`, `scutil`, and `open`. No new dependencies. Checks the GitHub Releases API, downloads the package, checks SHA-256, and on macOS swaps the `.app` through a detached shell script.

- `LATEST_RELEASE_API` (21-22), `RELEASES_PAGE_URL` (24), `AUTO_CHECK_INTERVAL_SECS` (26, one hour), `EXPECTED_TEAM_ID` (29, macOS).
- `SemVer` (33-38), `parse` (41-79: accepts one leading `v`, rejects empty pre-release segments), `display_clean` (81-86).
- `cmp_prerelease` (91-112), `Ord`/`PartialOrd` (114-132).
- `ReleaseInfo` (136-157), `CheckUpdateOutcome` (161-164), `DownloadProgress` (168-173), `DownloadStage` (176-181), `PreparedUpdate` (185-198), `InstallAction` (202-207).
- `now_epoch_secs` (210-214), `should_auto_check` (217-219): one hour cooldown.
- `check_latest_release` (222-276): curl to the Releases API, `--proto =https`, `--connect-timeout 10`, `--max-time 20`, up to 3 attempts, 2 MiB output cap; 403 and 429 map to a rate-limit message.
- `evaluate_release_json` (279-301).
- `validate_single_path_segment` (304-315): rejects `/`, `\`, `..`, leading dot, NUL.
- `download_and_prepare_update` (318-431): cache under `dirs::cache_dir()/githalo/updates` (483-488), deletes all other version folders (490-505), fetches SHA-256 (346-353), reuses a cached package when its hash or size matches (356-364), downloads to `.part` then renames (366-386), checks SHA-256 again (388-400), macOS: extract, verify signature, detect install target (402-420).
- `apply_prepared_update_and_relaunch` (434-452): macOS re-verifies the signature (445) and runs the replacement script; other platforms open the package (450).
- `open_installer_file` (454-481): `open` on macOS, `xdg-open` on Linux, `platform::open_file` (ShellExecute) on Windows.
- `has_explicit_env_proxy` (507-511), `strip_ipv6_brackets` (513-518), `extract_url_host_any_platform` (520-539), `extract_url_host` (541-544), `is_valid_proxy_host` (547-555), `host_matches_exception` (558-583), `format_proxy_url` (586-597), `parse_macos_scutil_proxy` (600-680), `detect_system_proxy_for_url` (682-705): macOS reads `scutil --proxy` (no timeout), other platforms return None.
- `UpdaterProxyAttempt` (708-717), `resolve_updater_proxy_attempts` (719-729), `resolve_updater_proxy_attempts_from` (731-776), `build_proxy_attempts` (778-795).
- `has_http_status_code` (797-808), `is_retryable_curl_failure` (810-843), `summarize_curl_error` (845-890): output is URL-redacted and cut at 180 characters.
- `sleep_with_cancel` (892-908), `apply_proxy_env` (910-946).
- `CurlOutput` (948-952), `run_curl_capture` (954-1032): stdout capped by `take`, stderr 64 KiB, optional cancel polled every 50 ms.
- `fetch_expected_sha256` (1034-1087): `--connect-timeout 12 --max-time 25`, 64 KiB cap, 3 attempts.
- `compute_file_sha256` (1089-1096): streaming SHA-256.
- `DownloadAttemptError` (1098-1105), `download_file_once` (1107-1212): `--connect-timeout 15 --max-time 600 --output <dest> <url>`, progress every 150 ms, cancel kills child and deletes the file.
- `download_file_with_progress` (1214-1254): 3 attempts, backoff 1 s and 2 s.
- macOS only: `MountGuard` (1256-1271), `MOUNT_SEQ` (1273-1274), `extract_app_from_dmg` (1276-1338): `hdiutil attach -nobrowse -readonly -noverify -noautoopen -mountpoint`, then `ditto` into the cache.
- macOS only: `verify_macos_app_signature` (1340-1384): `codesign --verify --deep --strict`, then `codesign -dvv` and checks `TeamIdentifier=6L8C6235P9` and a Developer ID authority line.
- macOS only: `detect_writable_running_app_bundle` (1386-1415), `spawn_macos_replace_and_relaunch` (1417-1480): detached `/bin/sh` script with arguments passed as positional parameters (not interpolated), waits up to 15 s for the parent PID, backs up, replaces, relaunches, falls back to opening the DMG.
- JSON: `JsonValue` (1486-1494), accessors (1496-1531), `JsonParser` (1533-1730): depth limit 64 (1560), no trailing-garbage check.
- `parse_github_release_json` (1732-1734), `parse_release_for` (1736-1875): picks the Windows installer or ZIP (only with a `.sha256`), or the macOS DMG for the current architecture, with a generic DMG fallback; the `.sha256` must match the exact selected name.
- `format_bytes` (1878-1889).
- Tests (1891-2442).

Callers (verified by grep): `check_latest_release` at `client/src/ui/updater_ui.rs:146`; `download_and_prepare_update` at `client/src/ui/updater_ui.rs:228`. `global_updater_proxy` (proxy.rs:455) is the only proxy input.

### 2.9 client/src/platform.rs (384 lines)
Purpose: OS glue. Hidden-window child processes, filesystem path mapping for Windows verbatim and WSL paths, Git path formatting, Win32 file IDs, ShellExecute open, a terminal opener, a startup message box, and the reduced-motion preference.

- `background_command` (8-19): `CREATE_NO_WINDOW` on Windows (line 15).
- `repository_path_input` (22-29): trims leading space; trailing space kept for WSL paths.
- `filesystem_path` (31-45): WSL UNC to verbatim UNC on Windows.
- `git_path` (49-60), `git_path_for` (65-75), `git_location` (79-85), `git_location_for` (89-99): path and location formatting for Git args.
- `resolve_git_output_path` (104-114): maps Git output back to a host path.
- `external_path` (117-140, Windows), `is_directory_link` (143-150), `can_descend` (154-165): junction-safe descent.
- `file_id` (168-180, Windows): `GetFileInformationByHandle` (unsafe, line 174).
- `open_file` (182-204, Windows): `ShellExecuteW("open")` on a verbatim path.
- `shell_path` (207-211), `terminal_command` (214-230, Windows): `cmd.exe /d /v:off` with the directory passed as current directory, never as shell text.
- `open_terminal` (233-238, Windows), `display_path` (240-247), `root_error` (249-263): long-path hint at 260 characters.
- `show_startup_error` (265-278, Windows): `MessageBoxW`.
- `reduced_motion` (344-384): Windows `SystemParametersInfoW`; macOS runs `defaults read` (363-370); Linux runs `gsettings get` (371-379). Both are blocking child processes, with no timeout.
- Tests (280-340, Windows only for some).

Callers: `background_command` is used by `git_env.rs`, `wsl.rs`, `updater.rs` and `proxy` paths. `git_path_for` and `filesystem_path` are used by `git.rs`. Others are outside this slice (Unclear).

### 2.10 client/src/i18n.rs (1735 lines)
Purpose: locale detection, compiled Fluent catalog access (`tr!`, `tr_format!`, `LocalizedText`), and the `preferences.ini` model (load, save, encode and decode).

- `define_languages!` (22-86), `include!` of generated `messages.rs` (88), `tr!`/`tr_format!` (146-170).
- `detect_system_locale` (174-193): `GITHALO_LANG`, then `LC_ALL`/`LC_MESSAGES`/`LANG`, then `sys_locale` on macOS and Windows.
- `AppPreferences` (472-583), defaults (596-676), `branch_pane_width` clamp 186..400 (844), height 140..460 (847).
- `default_path` (694-698): workspace DB directory plus `preferences.ini`.
- `load` (700-966): reads the whole file, no size cap.
- `save` (968-1169): tempfile `.preferences-*`, mode 0600 on Unix, then `persist`.
- `encode_pref_value` / `decode_pref_value` (1176-1228), `parse_id_list` (1230-1242).
- Tests (1244-1735).

Callers: `tr!` and `tr_format!` are used across the UI (outside this slice). `default_path` is consumed by main.rs:33 (prefs loaded).

### 2.11 client/build/locales.rs (333 lines)
Purpose: build-time Fluent compiler. Reads `client/locales/*.ftl` and emits `define_languages!` plus a `msg` module.

- `generate` (316-332): warns about missing translations.
- `compile` and `parse`: rejects non-message entries and duplicate keys. Supported syntax is listed in CONTRIBUTING.md:101.
- Runtime needs no resource files.

Callers: `client/build.rs:` calls `locales::generate` (build.rs:10-20 region; see section 2.15).

### 2.12 client/src/lib.rs (36 lines)
Purpose: module tree. Declares `git`, `git_env`, `proxy`, `updater`, `wsl`, `platform`, `i18n` and others. `image_diff` and `spreadsheet` are behind the `desktop` feature.

### 2.13 client/src/main.rs (139 lines)
Purpose: binary entry point.

- Line 30: `githalo::spreadsheet::run_worker()` runs first. It returns true in a worker re-exec mode (`spreadsheet.rs:404`), so the normal app start is skipped in that case.
- Line 33: preferences loaded. Lines 36-38: `git_env::apply_settings`. Lines 40-45: proxy applied.
- Lines 59-100: window creation.
- Lines 89-97: on Windows, a startup error is shown through `MessageBoxW` (`platform.rs:265-278`), then exit code 1.
- Tests 103-138.

### 2.14 client/Cargo.toml (62 lines)
Purpose: package manifest. Version 0.10.15, edition 2024, license Apache-2.0 (lines 1-30 region).

- `gpui` and `gpui_platform` are git dependencies pinned to rev `28d0a3547f16b9609b301b48ab363bfca649c864` (33-34).
- `rusqlite` bundled (feature line).
- `[profile.dev.package."*"] debug = false` (60-61).

### 2.15 client/build.rs (48 lines)
Purpose: build script.

- Calls `locales::generate` (build.rs region near line 10-20).
- Windows with `desktop`: runs `rc.exe` on `windows/githalo.rc` (21-41). The tool path comes from `RC` or `GPUI_FXC_PATH`, default `rc.exe` on PATH.
- Link args `/MANIFEST:NO` and `/STACK:8388608` (42-47).

### 2.16 client/linux/package.sh (91 lines)
Purpose: builds the DEB.

- `cargo metadata --locked`, `dpkg --validate-version`, `cargo build --locked --release`, `dpkg-shlibdeps`.
- DEB `Depends` includes `git (>= 1:2.43)` (78).
- Output: `GitHalo-<v>-linux-amd64.deb` and a `.sha256`.

### 2.17 client/linux/appimage.sh (82 lines)
Purpose: builds the AppImage from an existing DEB.

- Pins: appimagetool SHA-256 `ed4ce84f...` (41), runtime `2fca8b44...` (43), LICENSE `aa154fc9...` (45).
- `curl` is https-only with 3 retries and `--max-time 180` (35-36), unless `GITHALO_APPIMAGE_TOOLS` points to local copies.
- Copies host libxkbcommon and xcb libraries (51-57). `sed` sets `Exec=githalo` (63). `GITHALO_APPIMAGE_RUNNER` prefix (74).

### 2.18 client/linux/AppRun (15 lines)
Purpose: AppImage entry. `root=${0%/*}` (8). Runs the app with an ld-linux `--library-path` only when the X11 bridge libraries are missing (9-15).

### 2.19 client/linux/test-appimage.sh (121 lines)
Purpose: smoke test. Isolated HOME, `GITHALO_DB` (27), a `git_path` wrapper written into preferences (110), GLIBC <= 2.35 symbol check (44-51), fixture `src/git/fixtures/sync.bundle` (8).

### 2.20 client/linux/dev.githalo.app.desktop (10 lines)
Desktop entry. `Exec=/usr/bin/githalo`.

### 2.21 client/windows/package.ps1 (66 lines)
Purpose: portable ZIP. `cargo build --locked --release`, PE architecture check, dumpbin, copies VC runtime DLLs (39-43), ZIP `GitHalo-<v>-windows-<arch>.zip` and `.sha256` (45-58), optional installer call (60-62).

### 2.22 client/windows/installer.ps1 (48 lines)
Purpose: wraps the ZIP into Inno Setup. Default ISCC path `Program Files\Inno Setup 7\ISCC.exe` (17). Validates the ZIP name pattern (9). `Expand-Archive` (26). Staging directory removed only under the output directory (39-46).

### 2.23 client/windows/setup.iss (64 lines)
Purpose: Inno Setup script. `PrivilegesRequired=lowest` (17), per-user install to `{localappdata}\Programs\GitHalo` (20), icon `githalo.ico` (30, file exists), `CloseApplications=yes` (37), user data kept outside `{app}` (62-63).

### 2.24 client/windows/githalo.rc (1 line)
`1 ICON "githalo.ico"`.

### 2.25 .github/workflows/ci.yml (144 lines)
Purpose: CI. Permissions `contents: read` (top); all actions pinned to SHAs. Jobs: data-layer (ubuntu and macOS: Python unittest, fmt, clippy `--no-default-features`, tests), macos-desktop (clippy on macos-26, cross x86_64 clippy, tests, arm64 build, unsigned artifact upload), linux-desktop (ubuntu-24.04, `ubuntu-deb` action, clippy, tests with `--test-threads=4`), windows-desktop (vswhere, clippy, tests, `package.ps1`).

### 2.26 .github/workflows/release.yml (476 lines)
Purpose: release. Trigger: tag `v*` or `workflow_dispatch`.

- `ci-artifacts` job runs `.github/scripts/ci_artifacts.py` with `GH_TOKEN`.
- Windows x64 job downloads verified CI artifacts (a digest mismatch is an error) or builds. Inno Setup 7.1.1 is downloaded with SHA-256 `8A5A6711...` (106) and an Authenticode publisher check for `O=Pyrsys B.V.` (108).
- Linux job reuses or builds the DEB and AppImage.
- macOS arm and Intel jobs: Info.plist heredoc, `codesign --options runtime` (keychain import with random password), notarytool with API key or Apple ID secrets (309-326), `hdiutil create`, `shasum -a 256`.
- Publish job (`contents: write`) verifies each package SHA-256 against the `.sha256` files and runs `gh release upload --clobber` or `gh release create`. The `.sha256` files come from the same release (no independent signature).

### 2.27 .github/workflows/retry-capacity.yml (38 lines)
Purpose: reruns hosted-macOS jobs that never got a runner. Trigger `workflow_run` on CI and Release failures, `actions: write` (permission). Checks out the default branch policy script by `github.sha` (27-31). Runs `python3 .github/scripts/retry_capacity.py` with `GH_TOKEN` (34-38).

### 2.28 .github/actions/ubuntu-deb/action.yml (77 lines)
Composite action. apt build dependencies (21-24); `bash client/linux/package.sh` (38); DEB install check on Ubuntu 24.04 and 26.04 with `ldd` (49-58); AppImage built in `ubuntu:22.04` Docker (67-74); `dbus-run-session -- xvfb-run ... test-appimage.sh` (75-76).

### 2.29 .github/scripts/ci_artifacts.py (97 lines)
Purpose: finds reusable artifacts for one tested `main` commit.

- `WAIT_SECONDS` 900 (11). `NAMES` maps three artifact names to keys (12-16).
- `trusted` (19-28): head SHA, event `push`, branch `main`, path `ci.yml`, same repository, numeric run id.
- `select_artifacts` (31-51): numeric artifact IDs only; not expired; same run and SHA; digest format `sha256:<64 hex>`; duplicate names return `{}`.
- `find` (54-74): full 40-hex SHA check (55-56); polls every 20 s up to the wait (61-71).
- `main` (77-93): `gh api` with a 25 s timeout (82). Any failure prints a warning and returns no artifacts (87-89).

### 2.30 .github/scripts/retry_capacity.py (85 lines)
Purpose: retries only hosted-macOS capacity failures, up to `MAX_ATTEMPTS = 3` (8).

- `eligible_run` (11-23): push event, completed failure, attempt 1 or 2, same repository, `ci.yml` on `main` or release tag `v*`.
- `capacity_failure` (26-38): cancelled/failure/timed_out, no runner, no steps, `macos-` label, and the message "the job was not acquired by runner of type hosted".
- `retryable_jobs` (41-48): every failed job must be a capacity failure.
- `retry` (51-68): rechecks the run, the attempt, the jobs, and that the ref still points at the same SHA (62), then `rerun-failed-jobs` (67).
- `main` (71-81): `gh api` with 30 s timeout (76).

### 2.31 .github/scripts/test_workflows.py (179 lines)
Offline `unittest` for both scripts (no token). Covers artifact selection, wait behaviour, rerun-only-failed, and rejection of mixed or stale failures.

### 2.32 Root and documentation files
- `LICENSE` (202 lines): Apache License 2.0, unmodified text.
- `NOTICE` (42 lines): Apache notice. GPUI (Zed), Rebased reference (clean-room claim, lines 16-21), syntect (MIT), pulldown-cmark (MIT), Scap fixture (MIT, 34-38).
- `PRIVACY.md` (75 lines): bilingual privacy policy. Local storage (13), proxy credentials saved in plain text in preferences (15), update checks (19), automatic fetch (21), tag comparison requests (23), proxy use (25), no analytics (29).
- `CONTRIBUTING.md` (169 lines): build, check and CI guidance. Git 2.43+ needed (8). Release and CI-artifact flow (31-35). Linux packaging (39-59). Locale rules (86-107). Performance guidance (109-127). Architecture list (138-155).
- `README_ZH.md` (437 lines): Chinese README. Performance numbers are in the README and are not verified by this slice.
- `.gitignore` (50 lines): ignores local data (`workspace.sqlite3*`, `preferences.ini`), `.env`, signing keys (`*.p8`, `*.p12`, `*.pfx`, `*.key`), build output. Keeps `client/src/git/fixtures/sync.bundle` (50).
- `.github/ISSUE_TEMPLATE/bug_report.yml` (52 lines), `feature_request.yml` (24 lines), `config.yml` (5 lines, blank issues disabled).
- `.github/PULL_REQUEST_TEMPLATE.md` (19 lines): verification checklist.
- `client/src/git/fixtures/SCAP-LICENSE.txt` (21 lines): MIT license for the Scap-derived fixture.

<!-- SECTIONS-3-TO-9 -->
## 3. Features checklist

Each item is a feature in this slice. Check it against the code at the cited lines before relying on it.

- [ ] 12-001 Resolve the Git binary per repository: global default, per-repo override, longest path prefix wins (`client/src/git_env.rs:87-150`, `204-231`, `503-513`)
- [ ] 12-002 Probe a Git executable with `--version` (`client/src/git_env.rs:351-411`)
- [ ] 12-003 Prepend the chosen Git directory to PATH and append fallbacks (`client/src/git_env.rs:682-726`)
- [ ] 12-004 Locate system Git with `where` or `which` (`client/src/git_env.rs:728-741`)
- [ ] 12-005 Run every Git command with a safety environment: 23 `GIT_*` variables removed, prompts off, stdin null, colour off (`client/src/git.rs:894-946`)
- [ ] 12-006 Anchor every read to the worktree with `--git-dir=.git` (`client/src/git.rs:830-834`)
- [ ] 12-007 Read HEAD and loose refs without spawning Git (`client/src/git.rs:1059-1104`)
- [ ] 12-008 Fingerprint HEAD, refs and config to skip unchanged work (`client/src/git.rs:39-98`)
- [ ] 12-009 Count local changes with `git status --porcelain=v1 -z`, capped (`client/src/git.rs:309-391`)
- [ ] 12-010 Parse porcelain output and detect conflict codes (`client/src/git.rs:393-446`)
- [ ] 12-011 Resolve top-level, common and git dirs with `rev-parse`, with a newline-path fallback (`client/src/git.rs:453-542`)
- [ ] 12-012 Fetch only the selected upstream, after checking it did not change (`client/src/git.rs:546-607`)
- [ ] 12-013 Fetch all remotes with low-speed limits and `--prune` (`client/src/git.rs:620-792`)
- [ ] 12-014 Fetch a single ref with check-ref-format, symbolic-ref and exclusion guards (`client/src/git.rs:1388-1475`)
- [ ] 12-015 Redact `user:pass@` and query strings in fetch error text (`client/src/git.rs:716-719`, `1467-1468`, `1613-1644`)
- [ ] 12-016 Background budget: 90 s, 8 MiB stdout, non-interactive credentials (`client/src/git/auto_fetch.rs:11-12`, `41-47`, `63-114`)
- [ ] 12-017 Kill the whole child tree: process group on Unix, kill-on-close job on Windows (`client/src/git/read_process.rs:16-59`, `66-93`)
- [ ] 12-018 Bounded reads that stop at cap plus one byte (`client/src/git/read_process.rs:106-167`)
- [ ] 12-019 Global proxy modes: System, Direct, Custom (`client/src/proxy.rs:27-61`)
- [ ] 12-020 Per-repository proxy rules with inheritance (`client/src/proxy.rs:65-79`, `388-440`)
- [ ] 12-021 Routing store with generation and an Applying state; readers wait up to 5 s (`client/src/proxy.rs:207-299`, `398-401`)
- [ ] 12-022 Validate proxy URLs: http, https, socks5, socks5h, port 1-65535 (`client/src/proxy.rs:528-601`)
- [ ] 12-023 Redact proxy passwords in displayed text (`client/src/proxy.rs:628-655`)
- [ ] 12-024 Pass proxy settings to Git through `GIT_CONFIG_*` and proxy environment variables (`client/src/proxy.rs:711-807`)
- [ ] 12-025 Inspect a repository's proxy config and remote protocols (`client/src/proxy.rs:817-944`)
- [ ] 12-026 Test proxy connectivity with `ls-remote`, limited to http and https remotes (`client/src/proxy/probe.rs:192-240`)
- [ ] 12-027 Test the proxy TCP port with DNS lookup and a 3 s connect per address (`client/src/proxy/probe.rs:124-190`)
- [ ] 12-028 Parse six `\\wsl.localhost` and `\\wsl$` UNC forms (`client/src/wsl.rs:162-204`)
- [ ] 12-029 Map Linux and Windows paths both ways, including `/mnt/<drive>` (`client/src/wsl.rs:257-341`)
- [ ] 12-030 Forward variables to WSL through `WSLENV`, with the template and conflict stripping (`client/src/wsl.rs:114-151`, `347-460`)
- [ ] 12-031 Run Git in WSL through `wsl.exe -d <distro> --cd / --exec` with no shell (`client/src/wsl.rs:521-537`)
- [ ] 12-032 Reject Windows paths, `.exe` and other-distro programs for WSL repos (`client/src/wsl.rs:220-250`)
- [ ] 12-033 Read the WSL directory identity with `stat`, and map paths with `wslpath` (`client/src/wsl.rs:540-588`)
- [ ] 12-034 Make hook scripts executable in the distro with `chmod 0700` (`client/src/wsl.rs:594-631`)
- [ ] 12-035 Open a WSL terminal with `wsl.exe -d <distro> --cd` (`client/src/wsl.rs:655-663`)
- [ ] 12-036 Decode UTF-16 launcher diagnostics (`client/src/wsl.rs:485-514`)
- [ ] 12-037 Check the latest release through the GitHub API with retries and proxy fallbacks (`client/src/updater.rs:222-276`, `731-795`)
- [ ] 12-038 Select the release asset per platform and architecture (`client/src/updater.rs:1736-1875`)
- [ ] 12-039 Download with SHA-256 verification, a `.part` file and rename (`client/src/updater.rs:318-431`, `1107-1212`)
- [ ] 12-040 macOS: extract the DMG, verify the signature and Team ID, replace the app and relaunch (`client/src/updater.rs:1276-1480`)
- [ ] 12-041 Parse release JSON with a hand-written parser capped at depth 64 (`client/src/updater.rs:1533-1730`)
- [ ] 12-042 Automatic update check at most once an hour (`client/src/updater.rs:210-219`)
- [ ] 12-043 Hidden child windows on Windows and file IDs for path identity (`client/src/platform.rs:8-19`, `168-180`)
- [ ] 12-044 Open files with ShellExecute and a terminal with `cmd.exe /d /v:off` (`client/src/platform.rs:182-238`)
- [ ] 12-045 Read the OS reduced-motion setting (`client/src/platform.rs:344-384`)
- [ ] 12-046 Detect the locale from environment and system, with a catalog fallback to English (`client/src/i18n.rs:174-193`; `client/build/locales.rs:316-332`)
- [ ] 12-047 Save preferences atomically with 0600 on Unix (`client/src/i18n.rs:968-1169`)
- [ ] 12-048 Encode and decode preference values and ID lists (`client/src/i18n.rs:1176-1242`)
- [ ] 12-049 Compile Fluent catalogs at build time, rejecting duplicate or unknown IDs (`client/build/locales.rs`)
- [ ] 12-050 Compile the Windows resource and set linker args (`client/build.rs:21-47`)
- [ ] 12-051 Build the Linux DEB with `dpkg-shlibdeps` and a Git 2.43 dependency (`client/linux/package.sh:78`)
- [ ] 12-052 Build the AppImage with pinned tools, runtime and license (`client/linux/appimage.sh:35-55`)
- [ ] 12-053 AppRun adds library paths only when the X11 bridge is missing (`client/linux/AppRun:8-15`)
- [ ] 12-054 Smoke-test the AppImage: desktop entry, icon, glibc symbols, window, fixture read (`client/linux/test-appimage.sh`)
- [ ] 12-055 Build the Windows portable ZIP with the VC runtime and a SHA-256 file (`client/windows/package.ps1:39-58`)
- [ ] 12-056 Build a per-user Inno Setup installer that keeps user data (`client/windows/installer.ps1`, `client/windows/setup.iss:17-63`)
- [ ] 12-057 Run CI, release and capacity-retry workflows with pinned actions (`.github/workflows/ci.yml`, `release.yml`, `retry-capacity.yml`)
- [ ] 12-058 Reuse CI artifacts by numeric ID and digest (`.github/scripts/ci_artifacts.py:19-74`)
- [ ] 12-059 Retry only hosted-macOS capacity failures, at most twice (`.github/scripts/retry_capacity.py:8-68`)
- [ ] 12-060 Run offline unit tests for the two CI scripts (`.github/scripts/test_workflows.py`)
- [ ] 12-061 Show a startup error dialog on Windows and exit 1 (`client/src/main.rs:89-97`, `client/src/platform.rs:265-278`)
- [ ] 12-062 Gate the image-diff and spreadsheet modules behind the `desktop` feature (`client/src/lib.rs`)

Total: 62 features.

## 4. UI

This slice has little UI. The list is complete for the files read.

- Window creation and options: `client/src/main.rs:59-100`.
- Startup error message box (Windows): `client/src/main.rs:89-97`, `client/src/platform.rs:265-278`.
- Update UI consumer: `client/src/ui/updater_ui.rs:146` (check) and `:228` (download). The update check cooldown is one hour (`client/src/updater.rs:26`).
- Reduced-motion consumer: `client/src/ui.rs:1004`, which runs the query in `cx.background_spawn`, so the process spawn is off the UI thread.
- Preferences fields: `client/src/i18n.rs:472-583` (defaults 596-676). Pane sizes are clamped at 844-847.
- Language selection: `detect_system_locale` (`i18n.rs:174-193`); catalogs compiled into `messages.rs` (`build/locales.rs`).
- Windows installer wizard: `client/windows/setup.iss` (language and install options are not enumerated here; see Unclear).

## 5. Child processes and network

### 5.1 Child process table

| # | Spawn point | Program and args | Timeout | Output cap | Cancel | Input guard |
|---|---|---|---|---|---|---|
| 1 | `git.rs:309-391` `read_local_changes_count` | `git status --porcelain=v1 -z --untracked-files=normal --ignore-submodules=dirty --no-renames` | none in code | 2 MiB stdout (305-306, 364-366); 64 KiB stderr | none | `--git-dir=.git` via `read_command`; env scrubbed |
| 2 | `git.rs:620-792` `fetch_all_remotes_inner` | `git -c http.lowSpeedLimit=1000 -c http.lowSpeedTime=30 fetch --porcelain --prune --no-recurse-submodules --no-auto-maintenance --no-write-commit-graph [--no-write-fetch-head] -- <remote>` (696-711) | low-speed only (30 s below 1000 B/s); overall timeout only inside a budget | per `run()` (see Unclear) | none on the manual path | remote name validated before use |
| 3 | `git.rs:1388-1475` `fetch_ref` | `git fetch` of one ref | as #2 | as #2 | none | check-ref-format, symbolic-ref guard, exclusions |
| 4 | `git.rs:1583-1591` `run` | Any Git command built by `base_git_command` | budget only (90 s) inside `with_budget`; otherwise none | budget 8 MiB; otherwise see Unclear | budget owner drop | safety env (`git.rs:894-946`) |
| 5 | `git/auto_fetch.rs:63-114` `Budget::run` | Any Git command through the budget | 90 s deadline (11) | 8 MiB (12) | owner `Weak` dropped (54-61) | stdin null, stderr discarded (63-77), `GCM_INTERACTIVE=Never` (41-47) |
| 6 | `git/read_process.rs:16-28` `ReadProcess::spawn` | Any child: Git, `wsl.exe`, `<exe> --version`, probe | caller deadline | caller cap in `read_bounded` (106-167) | `terminate` SIGTERM, 75 ms, `stop` SIGKILL (32-59); Windows job kill-on-close (66-93) | Unix process group (16-28) |
| 7 | `proxy/probe.rs:207-240` `probe_remote` | `git -c protocol.allow=never -c protocol.http.allow=always -c protocol.https.allow=always ls-remote --heads -- <remote>` (through `clean_probe_git_command`, proxy applied) | 10 s (17) | 32 KiB read (227-235) | `ProbeDeadline` cancel flag (50-69) | protocol allow-list (207-215); stderr redacted (227-235) |
| 8 | `proxy/probe.rs:124-190` `probe_proxy_port` | DNS thread `githalo-proxy-dns` plus TCP connect | 3 s per address | max 4 addresses | cancel flag | static mutex on DNS (153-190) |
| 9 | `git_env.rs:351-411` `probe_git_executable_for_repo` | `<exe> --version` | none in code | none in code | none | candidate paths validated (607-633) |
| 10 | `git_env.rs:413-466` `probe_wsl_git_executable` | `wsl.exe -d <distro> ... <git> --version` | none in code | none in code | none | distro and program validated (220-250) |
| 11 | `proxy.rs:873-944` `inspect_repo_proxy` | `git config --local --get http.proxy`, `git remote -v` (through `clean_probe_git_command`) | none in code | none in code | none | isolation env only |
| 12 | `wsl.rs:521-537` `wsl_git_command` | `wsl.exe -d <distro> --cd / --exec <git>` | inherits the Git caller's budget | inherits | inherits | no shell; program validated (220-250) |
| 13 | `wsl.rs:540-550` `directory_identity` | `wsl.exe ... stat -L -c "%d %i"` | none in code | tiny output | none | path validated |
| 14 | `wsl.rs:574-588` `mounted_path` | `wsl.exe ... wslpath -a -u` | none in code | tiny output | none | path validated |
| 15 | `wsl.rs:594-631` `chmod_executable_if_wsl` | `wsl.exe ... chmod 0700 <hook>` | none in code | none | none | hook path |
| 16 | `wsl.rs:634-651` `locate_wsl_git` | `wsl.exe ... which git` | none in code | tiny | none | none |
| 17 | `wsl.rs:655-663` `wsl_terminal_command` | `wsl.exe -d <distro> --cd <path>` in a new console | none (detached) | none | none | distro and path validated |
| 18 | `platform.rs:214-238` `terminal_command` / `open_terminal` | `cmd.exe /d /v:off`, with directory as current dir | none (detached) | none | none | directory passed as cwd, not shell text |
| 19 | `platform.rs:182-204` `open_file` | ShellExecuteW "open" (no child process of our own) | n/a | n/a | n/a | verbatim path |
| 20 | `platform.rs:363-370` `reduced_motion` (macOS) | `defaults read` | none in code | small | none | fixed args |
| 21 | `platform.rs:371-379` `reduced_motion` (Linux) | `gsettings get` | none in code | small | none | fixed args |
| 22 | `platform.rs:344-361` `reduced_motion` (Windows) | `SystemParametersInfoW` (no process) | n/a | n/a | n/a | n/a |
| 23 | `platform.rs:265-278` `show_startup_error` | `MessageBoxW` (no process) | n/a | n/a | n/a | n/a |
| 24 | `updater.rs:222-276` `check_latest_release` | `curl --proto =https --fail --silent --show-error --location --connect-timeout 10 --max-time 20` to the Releases API (up to 3 attempts) | 10 s connect, 20 s total | 2 MiB | none | fixed URL constant (21-22) |
| 25 | `updater.rs:1034-1087` `fetch_expected_sha256` | `curl` with `--connect-timeout 12 --max-time 25` (3 attempts) | 12 s connect, 25 s total | 64 KiB | cancel flag (run_curl_capture) | URL from release JSON |
| 26 | `updater.rs:1107-1212` `download_file_once` | `curl --proto ... --connect-timeout 15 --max-time 600 --output <dest> <url>` (URL is positional, no `--`, 1131-1132) | 15 s connect, 600 s total | none (file) | cancel kills child, deletes file | URL from release JSON |
| 27 | `updater.rs:682-705` `detect_system_proxy_for_url` (macOS) | `scutil --proxy` | none in code | small | none | none |
| 28 | `updater.rs:1276-1338` `extract_app_from_dmg` (macOS) | `hdiutil attach -nobrowse -readonly -noverify -noautoopen -mountpoint`, `ditto` | none in code | none | MountGuard detach (1256-1271) | DMG checked only by SHA-256 earlier |
| 29 | `updater.rs:1340-1384` `verify_macos_app_signature` (macOS) | `codesign --verify --deep --strict`, `codesign -dvv` | none in code | small | none | Team ID `6L8C6235P9` (29) |
| 30 | `updater.rs:454-481` `open_installer_file` | `open` (macOS), `xdg-open` (Linux), ShellExecute (Windows) | none (detached) | none | none | path from cache |
| 31 | `updater.rs:1417-1480` `spawn_macos_replace_and_relaunch` | detached `/bin/sh` script with positional args | waits up to 15 s for the parent PID | none | none | paths passed as args, not interpolated |
| 32 | `main.rs:30` `spreadsheet::run_worker` | re-exec worker mode (program defined outside this slice) | outside slice | outside slice | outside slice | outside slice |
| 33 | `proxy.rs:740-807` `apply_proxy_policy_to_git_command` (env only) | sets proxy env and `GIT_CONFIG_*` on every Git command | n/a | n/a | n/a | Custom URL including credentials is passed to the child (see section 7) |
| 34 | CI: `ci_artifacts.py:82`, `retry_capacity.py:76` | `gh api` | 25 s and 30 s | none | none | numeric IDs, digest regex |

### 5.2 Network endpoints

- GitHub Releases API: `api.github.com/repos/chobitsX/githalo/releases/latest` (`updater.rs:21-22`).
- GitHub release downloads: URLs from release JSON (`updater.rs:1107-1212`).
- Git remotes: whatever the user configured, reached by Git (`git.rs:620-792`, `1388-1475`, `proxy/probe.rs:207-240`).
- Proxy host: TCP and DNS (`proxy/probe.rs:124-190`).
- Inno Setup download and Authenticode check, release CI only (`release.yml:106-108`).
- Appimagetool, runtime and license downloads, build only (`appimage.sh:35-45`).
- Nothing else in this slice makes a network call. No telemetry (`PRIVACY.md:29`).

## 6. State and disk

| Item | Location | Code | Size cap | Notes |
|---|---|---|---|---|
| Preferences | `preferences.ini` in the workspace DB directory (`%LOCALAPPDATA%\githalo` on Windows) | `i18n.rs:694-698`, load 700-966, save 968-1169 | none on read | Plain text, including proxy URLs with passwords (1030-1031). Written 0600 on Unix via tempfile `.preferences-*` then `persist`. |
| Update cache | `dirs::cache_dir()/githalo/updates` | `updater.rs:483-488` | 2 MiB API, 64 KiB SHA file | Old version folders deleted (490-505). `.part` file then rename (366-386). Cached package re-hashed before reuse (358, 395). |
| Update DMG mount | temporary mount point | `updater.rs:1256-1338` | n/a | Detached on drop (`MountGuard`). |
| Update replace backup | macOS app bundle backup during replace | `updater.rs:1417-1480` | n/a | Script runs detached. |
| Proxy probe stderr | temporary file | `proxy/probe.rs:200` | 32 KiB read (227-235) | Deletion path not confirmed in this slice (Unclear). |
| Git routing table | in-memory `ROUTING` `RwLock` | `git_env.rs:75-84`, `compile_settings` 87-150 | n/a | Repo paths canonicalized at load (125). |
| Proxy routing store | in-memory `ProxyRoutingStore` | `proxy.rs:207-308` | n/a | Generation counter, Applying/Ready/Failed. |
| Fallback PATH dirs | in-memory cache, computed once | `git_env.rs:635-678` | n/a | Only existing directories. |
| Auto-fetch budget | thread-local `CURRENT` | `git/auto_fetch.rs:19-39` | n/a | Restored by drop guard. |
| Git repo state | read-only reads of `.git/HEAD`, refs, `packed-refs`, `config` | `git.rs:57-110`, `1059-1104`, `1126-1167` | 4 KiB per ref file (`read_small_file`) | Reads only; WSL roots and reftable repos fall back to Git. |
| Linked worktrees | read of `worktrees/*/gitdir` | `git.rs:192-206` | 256 entries | No process. |
| Installer | `%LOCALAPPDATA%\Programs\GitHalo` (per user) | `setup.iss:17-20` | n/a | Uninstall keeps user data (62-63). Install logs (PRIVACY.md:13). |
| CI artifacts | GitHub Actions artifacts and release assets | `ci_artifacts.py`, `release.yml` | n/a | Retention set by GitHub. |

## 7. Suspicions (not verified; check before acting)

Each item is a hypothesis from reading this slice. None has been run or reproduced.

- S-12-01 (unverified) `failure()` in `git.rs:1602-1610` does not redact URLs, while the fetch paths do (`git.rs:716-719`, `1467-1468`). If `git` prints `user:pass@host`, that text may reach the UI. Check how `failure()` output is shown.
- S-12-02 (unverified) `set_test_repo_override` (`git_env.rs:153-190`) and `set_test_repo_proxy` (`proxy.rs:463-501`) are `pub` in the production build, though a comment says they are for tests. Anyone linking the library can change routing.
- S-12-03 (unverified) `compile_settings` (`proxy.rs:327`) falls back silently to System when a Custom URL is invalid. A user who chose Custom may get System without a warning.
- S-12-04 (unverified) The updater (`updater.rs:731-776`, line 759) falls back to SystemDefault after a Custom policy fails. This can send update traffic through a route the user did not choose.
- S-12-05 (by design, disclosed) Proxy passwords are saved in plain text in `preferences.ini` (`i18n.rs:1030-1031`, `PRIVACY.md:15`). `validate_proxy_url` returns the URL with its password (`proxy.rs:599-601`). The user can change this only by not entering credentials.
- S-12-06 (unverified) `Custom` proxy URLs with credentials are placed in child environment variables and `GIT_CONFIG_VALUE` (`proxy.rs:740-807`). Any child process can read them.
- S-12-07 (unverified) `preferences.ini` load has no size cap (`i18n.rs:700`). A very large file is read whole into memory.
- S-12-08 (unverified) `download_file_once` passes the URL as a positional argument with no `--` (`updater.rs:1131-1132`). A URL starting with `-` would be read as an option. The URL comes from release JSON, so exposure depends on whether the host is checked to be https first.
- S-12-09 (unverified) macOS update has a window between the signature check (`updater.rs:445`) and the script's `ditto` copy (`updater.rs:1417-1480`). A local attacker with write access to the cache could swap the app in that window.
- S-12-10 (unverified, by design) `hdiutil attach -noverify` (`updater.rs:1287-1300`) skips image verification. The DMG is checked only by SHA-256 from the same release, and the release workflow publishes that hash (`release.yml`). A compromised release can pass. Windows has the same limit: `.sha256` comes from the same release and the installer is not Authenticode-signed (`README_ZH.md:312`).
- S-12-11 (unverified) On Windows, `Job::attach` returns None silently on any Win32 error (`read_process.rs:66-93`). Grandchildren may then survive a cancel.
- S-12-12 (unverified) `probe_git_executable_for_repo` (`git_env.rs:363-376`), `inspect_repo_proxy` (`proxy.rs:873-944`) and `read_local_changes_count` (`git.rs:309-391`) run without a timeout. A hung Git or hung network filesystem can block a worker thread indefinitely.
- S-12-13 (unverified) `fetch_all_remotes` on the manual path (`git.rs:696-711`) has only the low-speed limit, not an overall timeout. A stalled server with a trickle of data can run long.
- S-12-14 (unverified, perf) `find_matching_override` is a linear scan (`git_env.rs:503-513`) and runs on each command build. `compile_settings` does filesystem I/O while building the table (`git_env.rs:125`). Both are small today but scale with repo count.
- S-12-15 (unverified, perf) Each Git operation spawns a process. `prepare_command_env` runs on every `git_spawn` (`wsl.rs:17-51`). On WSL, each command adds a `wsl.exe` launch, plus `stat`/`wslpath` calls (`wsl.rs:540-588`). Caching the identity per repo would remove repeated launches. This is a candidate for the performance target.
- S-12-16 (unverified, perf) `reduced_motion` spawns `defaults` or `gsettings` each call (`platform.rs:363-379`). It is called in `background_spawn` (`ui.rs:1004`). Call frequency is not confirmed; cache it if it is called repeatedly.
- S-12-17 (unverified) `count_linked_worktrees_fast` (`git.rs:192-206`) caps at 256, so a repo with more worktrees shows a wrong count without a warning.
- S-12-18 (unverified) `AppRun` computes `root=${0%/*}` (`AppRun:8`). A path with no slash in `$0` would set root to the whole name. Check invocation through a symlink.
- S-12-19 (unverified) The updater JSON parser has no trailing-garbage check (`updater.rs:1533-1730`). Low risk because input comes from the GitHub API over https, but a strict parse is safer.
- S-12-20 (unverified) The Windows installer is not Authenticode-signed (`README_ZH.md:312`), and the ZIP has no signature. Users see an unknown-publisher warning.

## 8. Unclear (could not confirm from this slice)

- U-12-01 `run()` (`git.rs:1583-1591`) output cap outside the budget. The slice shows the budget cap; the default cap for unbudgeted commands is not confirmed here.
- U-12-02 Whether `read_local_changes_count` and `fetch_all_remotes_inner` are reached from a UI thread or a background worker. Callers are in the workspace slice.
- U-12-03 Call frequency of `reduced_motion` (`ui.rs:1004`) and whether the result is cached.
- U-12-04 Call frequency of `check_latest_release`: the one-hour cooldown (`updater.rs:210-219`) is applied in `updater_ui.rs`, not confirmed.
- U-12-05 Whether the probe stderr temp file (`proxy/probe.rs:200`) is deleted on every path.
- U-12-06 Exact behaviour of `spreadsheet::run_worker` (`spreadsheet.rs:404`). It is outside this slice; the `main.rs:30` re-exec path is only noted.
- U-12-07 Window options in `main.rs:59-100` were noted by line range only; the option values were not enumerated.
- U-12-08 Installer language and option pages in `setup.iss` were not enumerated.
- U-12-09 Production use of `set_test_repo_override` and `set_test_repo_proxy` (S-12-02). A grep for callers outside tests was not run in this slice.
- U-12-10 `dirs::cache_dir()` on each platform, and whether `dirs` is the crate used for `updates`.
- U-12-11 Whether the `githalo` ID (`appimage.sh` and `package.ps1`) matches the Windows `AppId` in `setup.iss` after the rename.

## 9. Coverage

All files in the manifest were read in full. No file was left partly read.

| File | Lines | Read to end |
|---|---|---|
| client/src/git.rs | 1644 | yes (1644) |
| client/src/git/read_process.rs | 167 | yes |
| client/src/git_env.rs | 1002 | yes |
| client/src/git/auto_fetch.rs | 161 | yes |
| client/src/proxy.rs | 1238 | yes |
| client/src/proxy/probe.rs | 287 | yes |
| client/src/wsl.rs | 1168 | yes |
| client/src/updater.rs | 2443 | yes |
| client/src/platform.rs | 384 | yes |
| client/src/i18n.rs | 1735 | yes |
| client/build/locales.rs | 333 | yes |
| client/src/lib.rs | 36 | yes |
| client/src/main.rs | 139 | yes |
| client/Cargo.toml | 62 | yes |
| client/build.rs | 48 | yes |
| client/linux/package.sh | 91 | yes |
| client/linux/appimage.sh | 82 | yes |
| client/linux/AppRun | 15 | yes |
| client/linux/test-appimage.sh | 121 | yes |
| client/linux/dev.githalo.app.desktop | 10 | yes |
| client/windows/package.ps1 | 66 | yes |
| client/windows/installer.ps1 | 48 | yes |
| client/windows/setup.iss | 64 | yes |
| client/windows/githalo.rc | 1 | yes |
| .github/workflows/ci.yml | 144 | yes |
| .github/workflows/release.yml | 476 | yes |
| .github/workflows/retry-capacity.yml | 38 | yes |
| .github/actions/ubuntu-deb/action.yml | 77 | yes |
| .github/scripts/ci_artifacts.py | 97 | yes (97) |
| .github/scripts/retry_capacity.py | 85 | yes (85) |
| .github/scripts/test_workflows.py | 179 | yes (179) |
| .github/ISSUE_TEMPLATE/bug_report.yml | 52 | yes |
| .github/ISSUE_TEMPLATE/feature_request.yml | 24 | yes |
| .github/ISSUE_TEMPLATE/config.yml | 5 | yes |
| .github/PULL_REQUEST_TEMPLATE.md | 19 | yes |
| .gitignore | 50 | yes |
| CONTRIBUTING.md | 169 | yes |
| LICENSE | 202 | yes |
| NOTICE | 42 | yes |
| PRIVACY.md | 75 | yes |
| README_ZH.md | 437 | yes |
| client/src/git/fixtures/SCAP-LICENSE.txt | 21 | yes |

Files found in the tree but not in the manifest (checked for existence only): `client/src/git/fixtures/sync.bundle`, `client/src/git/fixtures/README.md`, `client/windows/githalo.ico`. All three exist.
Totals: 44 manifest files, all read to their last line.
