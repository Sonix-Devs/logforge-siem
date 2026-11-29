# Detection Rules

## Rule types

1. **Threshold (`threshold`)**: fires when `>= threshold` events matching `query` occur for the same `group_key` within `window_seconds`. Cooldown prevents re-firing for the same key until the window elapses.
2. **Sequence (`sequence`)**: fires only when 2 or more step queries match in strict chronological order for the same `group_key` within `window_seconds`.
3. **Rate change (`rate_change`)**: fires when the event rate in `short_window_seconds` is at least `factor` times the rate in `baseline_window_seconds` and meets `min_events`.
4. **First seen (`first_seen`)**: records observed values of `value_field` per `scope_field` and fires when a previously unseen value appears after baseline initialization.
5. **Absence (`absence`)**: tracks the last event timestamp per `group_key` and fires when silence exceeds `max_silence_seconds`.
6. **Distinct count (`distinct_count`)**: fires when a single `group_key` appears with `>= threshold` distinct `distinct_field` values inside `window_seconds` (for example lateral movement across hosts).

![CorrelationEngine dispatching to six evaluators, with window state saved to SQLite and fired alerts dispatched](images/detection-rules.svg)
*`CorrelationEngine` feeds all six evaluators, saves open windows to `rule_state`, and dispatches every fired alert.*

## Restart persistence

After every ingested batch, `LogforgeService` exports `PersistedRuleState` for every active rule into `rule_state.state_json`. Reopening the database restores open threshold buckets, partial sequence steps, seen sets, and distinct-value windows.

## Rule packs and starter pack

Export and import rules as validated JSON packs:

```bash
logforge rule export my-rules.json
logforge rule import my-rules.json --dry-run
logforge rule import my-rules.json
```

The bundled starter pack (`starter_rule_pack`) covers:
- `SSH Brute Force by Source IP` (`T1110`, `T1110.001`)
- `SSH Failure Followed by Success` (`T1110`, `T1078`)
- `Windows Account Logon Failure Burst` (`T1110.003`)
- `Web Path Traversal Probe` (`T1190`, `T1083`)
- `Web Scanner 404 Burst` (`T1595.002`)
- `Firewall Deny Spike` (`T1046`)
- `Privilege Escalation Command` (`T1548.003`, `T1098`)
- `Lateral Movement Multi-Host User` (`T1021`, `T1078`)
