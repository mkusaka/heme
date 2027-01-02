# Per-ID original test behavior. Keep metadata differences visible but separate.
# Inputs are the native receipt and the report runner receipt, in that order.
def count: type == "number" and . >= 0 and floor == .;
def nonempty: type == "string" and length > 0;
def notices: type == "array" and all(.[]; type == "object" and (.name | nonempty) and (.why | nonempty));
def identity: [.id, .name, .path];
def index_ids: map({key:.id, value:.}) | from_entries;
def behavior: {stop, detail, stdout, stderr};
def ordinary_stop: . == "Complete" or . == "Failed" or . == "Skipped" or . == "Timeout" or . == "Crash";
def valid_plan:
    .engine == "native" and (.limit_ms | count and . > 0) and
    (.first | count) and (.cases | count and . > 0) and
    (.widths | type == "array" and all(.[]; count)) and
    (.tape | type == "boolean") and (.fibers | type == "boolean");
def executed:
    . as $choice | .cached == false and .refusal == "" and valid_plan and
    (.observation | type == "object" and (.ran | count and . > 0) and (.stop | ordinary_stop) and
        .engine == "native" and
        .ran <= $choice.cases and (.stop != "Complete" or .ran == $choice.cases) and
        (.detail | type == "string") and (.stdout | type == "string") and (.stderr | type == "string"));
def explicit_refusal: .cached == false and (.refusal | nonempty) and .observation == null;
def not_run: .cached == false and .refusal == "" and (.observation == null or .observation.ran == 0);
def plan: {engine, limit_ms, first, cases, widths, tape, fibers};
def valid_totals:
    [.choices[] | select(executed) | .observation.stop] as $stops |
    ([$stops[] | select(. == "Skipped")] | length) as $runtime_skipped |
    (.exclusions | notices) and (.refusals | notices) and .refused == (.refusals | length) and
    .passed == ([$stops[] | select(. == "Complete")] | length) and
    .failed == ($stops | length) - .passed - $runtime_skipped and
    .skipped == (.exclusions | length) + $runtime_skipped and
    .ok == (.failed == 0 and .refused == 0 and .passed + $runtime_skipped == .picked) and
    .exit_code == (if .ok then 0 elif .failed > 0 then 1 else 2 end);
def valid_report:
    .listing == false and .cached == 0 and (.picked | count and . > 0) and (.executed | count) and
    (.refused | count) and (.choices | type == "array") and .picked == (.choices|length) and
    .picked == ([.choices[].id] | unique | length) and
    .executed == ([.choices[] | select(executed)] | length) and
    all(.choices[]; (.id | nonempty) and (.name | nonempty) and (.path | nonempty) and
        .cached == false and (.refusal | type == "string") and
        (executed or explicit_refusal or not_run)) and
    .refused >= ([.choices[] | select(explicit_refusal)] | length) and valid_totals;
def changed($l; $r): ([($l | keys[]), ($r | keys[])] | unique |
    map(. as $key | select($l[$key] != $r[$key])));
def classify($n; $r):
    if $r | explicit_refusal then {class:"refused", reason:$r.refusal}
    elif ($r | executed) and ($n | executed | not) then
        {class:"native_unavailable", reason:($n.refusal | if length > 0 then . else "no native execution observed" end)}
    elif $r | executed then
        ($n.observation|behavior) as $nb |
        ($r.observation|behavior) as $rb |
        {class:(if $nb==$rb then "equal" else "different" end),
         behavior_changed:changed($nb; $rb), cone_changed:($n.cone!=$r.cone),
         metadata_changed:changed(($n | del(.observation,.cone)); ($r | del(.observation,.cone)))}
    else {class:"unrun"} end;
if length != 2 then error("expected exactly two original-test receipts") else .[0] as $native | .[1] as $rust |
    (if ($scope | type) == "array" then $scope else [$scope] end) as $paths |
    ($ARGS.named.deadline_ms // 30000) as $deadline |
    [$native.choices[]?.id] as $ids |
    if ($deadline | count and . > 0 | not) or
        (($ARGS.named | has("expected_ids")) and
            ($ARGS.named.expected_ids | type != "array" or sort != ($ids | sort))) or
        (([$native,$rust] | all(.[]; valid_report)) | not) or
        ([$native,$rust] | any(.[]; (.target | nonempty | not) or (.release | type != "boolean") or
                                   (.guard | nonempty | not) or (.sanitizer | nonempty | not))) or
        ($native | {target,release,guard,sanitizer}) != ($rust | {target,release,guard,sanitizer}) or
        ([$native.choices[] | identity] | sort) != ([$rust.choices[] | identity] | sort) or
        ([$native.choices[].path] | unique | sort) != ($paths | unique | sort) or
        ([$native,$rust] | any(.[].choices[]; executed and .limit_ms != $deadline)) then
        error("invalid or unmatched original-test execution receipts")
    else
        ($rust.choices | index_ids) as $by_id |
        [$native.choices[] | . as $n | $by_id[$n.id] as $r |
         if ($r | executed) and ($n | executed) and (($n | plan) != ($r | plan) or $n.observation.ran != $r.observation.ran) then
             error("different test execution plan or case count for " + $n.id)
         else
             {id:$n.id, name:$n.name, source:$n.path, native_stop:$n.observation.stop, rust_stop:$r.observation.stop} + classify($n; $r)
         end] as $rows |
        {rows:$rows, scope_metadata_changed:changed(
             ($native | {target,scope,requested_engine,release,guard,sanitizer,source});
             ($rust | {target,scope,requested_engine,release,guard,sanitizer,source})),
         counts:{native_ran:$native.executed, rust_ran:$rust.executed,
           equal:([$rows[] | select(.class=="equal")] | length), different:([$rows[] | select(.class=="different")] | length),
           refused:([$rows[] | select(.class=="refused")] | length), unrun:([$rows[] | select(.class=="unrun")] | length),
           native_unavailable:([$rows[] | select(.class=="native_unavailable")] | length),
           cone_changed:([$rows[] | select(.cone_changed==true)] | length)},
         aggregate_refusals:$rust.refusals}
    end
end
