# Package names and saved generations: bunny itself knows them, so ask it.
# Succeeds when Tab was pressed on one of those; anything else (an option, a
# file, another command) is left to _bunny.
_bunny_names() {
    local answer line word about
    answer=$(command bunny tab-names -- "${COMP_WORDS[@]:1:COMP_CWORD}" 2>/dev/null) || return 1
    # No match means no such name: don't offer the files in this folder.
    compopt +o default +o bashdefault 2>/dev/null
    COMPREPLY=()
    while IFS= read -r line; do
        [[ -n $line ]] && COMPREPLY+=("${line%%$'\t'*}")
    done <<<"$answer"
    # bash has no place for a description, so when it's only listing (63: Tab
    # twice; 33: the "show-all-if-ambiguous" setting) it goes in the word.
    # Never with one match left: that one is typed for you.
    if [[ ${#COMPREPLY[@]} -gt 1 && ( $COMP_TYPE == 63 || $COMP_TYPE == 33 ) ]]; then
        COMPREPLY=()
        while IFS=$'\t' read -r word about; do
            COMPREPLY+=("$word${about:+  ($about)}")
        done <<<"$answer"
    fi
    return 0
}
