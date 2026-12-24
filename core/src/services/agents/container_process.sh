# The wrapper name is a separate argument. Match only processes for this agent.
for pid in $(ps -C codex -C "$3" -o pid=); do
    proc=/proc/$pid
    grep -zFxq "ARC_AGENT_ID=$1" "$proc/environ" 2>/dev/null || continue
    if [ "$2" = stop ]; then
        kill -TERM "$pid" 2>/dev/null || continue
    elif [ "$(cat "$proc/comm")" = codex ] && ps -p "$pid" -o stat= | grep -q '+'; then
        echo codex
        readlink "$proc"/fd/* | while IFS= read -r path; do
            case "$path" in
                */sessions/*/rollout-*.jsonl) printf '%s\n' "${path##*/sessions/}"; break ;;
            esac
        done
        exit 0
    fi
done
