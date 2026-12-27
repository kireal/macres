# Invoked as a fixed argument to /bin/zsh -df -c over SSH. No substitutions
# from the user. Keep stdin for an empty acknowledgement after every frame.
export LC_ALL=C
[[ $(/usr/bin/uname -s) == Darwin ]] || exit 71
zmodload zsh/datetime zsh/zselect || exit 71
total=$(/usr/sbin/sysctl -n hw.memsize) || exit 71
page=$(/usr/sbin/sysctl -n hw.pagesize) || exit 71
[[ $total == <-> && $page == <-> ]] || exit 71

# Match the macmon physical footprint calculation. Only the byte count
# leaves this Mac. When counters are missing, mark RAM as unavailable.
memory() {
    local active inactive wired speculative compressed purgeable external line val
    for line in "${(@f)$(/usr/bin/vm_stat)}"; do
        val=${line##* }
        val=${val%.}
        [[ $val == <-> ]] || continue
        case "$line" in
            "Pages active:"*) active=$val ;;
            "Pages inactive:"*) inactive=$val ;;
            "Pages wired down:"*) wired=$val ;;
            "Pages speculative:"*) speculative=$val ;;
            "Pages occupied by compressor:"*) compressed=$val ;;
            "Pages purgeable:"*) purgeable=$val ;;
            "File-backed pages:"*) external=$val ;;
        esac
    done
    used=-
    if [[ -n $active && -n $inactive && -n $wired && -n $speculative &&
          -n $compressed && -n $purgeable && -n $external ]]; then
        used=$(( (active + inactive + wired + speculative + compressed - purgeable - external) * page ))
        (( used < 0 )) && used=0
        (( used > total )) && used=$total
    fi
}

# top delta mode yields interval bytes. No per-process rows (-n 0), no
# shared-library or VM object walks. The first frame only sets a baseline.
exec 3<&0
seq=0
sent=0
idle=-
down=-
up=-
/usr/bin/top -l 0 -s 2 -n 0 -R -F -c d </dev/null 3<&- |
while IFS= read -r row; do
    case "$row" in
        "CPU usage:"*)
            words=(${=row})
            idle=${words[7]%%%}
            ;;
        "Networks: packets:"*)
            words=(${=row})
            down=${words[3]#*/}
            up=${words[5]#*/}
            ;;
        "Disks:"*)
            now=$EPOCHREALTIME
            words=(${=row})
            rd=${words[2]#*/}
            wr=${words[4]#*/}
            # Keep draining top at its own cadence while a reply is in
            # flight. Never send a backlog of old readings after a stall.
            frame=$seq
            (( ++seq ))
            counters=("$idle" "$down" "$up")
            idle=-
            down=-
            up=-
            if (( frame )); then
                if ! zselect -r 3 -t 0; then
                    (( now >= sent && now - sent < 12 )) || break
                    continue
                fi
                IFS= read -r -t 0.2 -u 3 ack && [[ -z $ack ]] || break
            fi
            memory
            print -r -- "MR1 $frame $now $counters[1] $used $total $counters[2] $counters[3] $rd $wr" || break
            sent=$now
            ;;
    esac
done
