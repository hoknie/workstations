#!/usr/bin/env bash
# Rebuild CHANGELOG.md or print the changes for a published tag.
set -euo pipefail
export LC_ALL=C
cd "$(git rev-parse --show-toplevel)"

if [[ $(git rev-parse --is-shallow-repository) == true ]]; then
    echo "Fetch the complete history and tags before generating release notes." >&2
    exit 1
fi

# Include both annotated and lightweight stable tags reachable from this commit.
tags() {
    git tag --merged "$1" --sort=-version:refname --list 'v*' |
        awk '/^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$/'
}

# Adapted from ai-pipeline. Use the subject for display and the body only
# for recognizing breaking-change footers. Commit text never runs in a shell.
entries() {
    local end=$1 previous=$2 range=$1
    if [[ -n $previous ]]; then range="refs/tags/$previous..$end"; fi
    git log --no-merges --format='%h%x1f%s%x1f%b%x1e' "$range" -- | awk '
    BEGIN {
        RS = "\036"; FS = "\037"
        count = split("breaking feat fix perf refactor docs build test other", order, " ")
        title["breaking"]="Breaking changes"; title["feat"]="Features"
        title["fix"]="Fixes"; title["perf"]="Performance"; title["refactor"]="Changes"
        title["docs"]="Documentation"; title["build"]="Build and CI"
        title["test"]="Tests"; title["other"]="Other changes"
    }
    {
        hash=$1; sub(/^[\n]+/, "", hash)
        subject=$2
        if (!length(subject) || subject ~ /^chore(\(release\))?: (bump version|release)/) next
        if (seen[tolower(subject)]++) next
        text=subject; group="other"; scope=""
        if (match(subject, /^[A-Za-z]+(\([^()]*\))?!?: /)) {
            head=substr(subject, 1, RLENGTH-2)
            text=substr(subject, RLENGTH+1)
            breaking=sub(/!$/, "", head)
            pos=index(head,"(")
            if (pos) {
                scope=substr(head,pos+1,length(head)-pos-1)
                head=substr(head,1,pos-1)
            }
            if (head=="ci") head="build"
            if (head in title) group=head
            if (breaking) group="breaking"
        }
        if ($3 ~ /(^|\n)BREAKING[ -]CHANGE:/) group="breaking"
        text=toupper(substr(text,1,1)) substr(text,2)
        if (scope!="") text=scope " - " text
        gsub(/</,"\\&lt;",text)
        lines[group]=lines[group] "- " text " (" hash ")\n"
    }
    END {
        for (i=1; i<=count; i++) {
            group=order[i]
            if (!(group in lines)) continue
            printf "%s### %s\n\n%s", printed ? "\n" : "", title[group], lines[group]
            printed=1
        }
        if (!printed) print "No notable changes."
    }'
}

section() {
    local tag=$1 previous
    previous=$(tags "refs/tags/$tag" | awk -v current="$tag" '$0!=current && !found {print; found=1}')
    entries "refs/tags/$tag" "$previous"
}

versions=$(tags HEAD)
case ${1:-rebuild} in
    section)
        tag=${2:-}
        if [[ -z $tag || $tag == *[!v0-9.]* ]] || ! grep -Fxq -- "$tag" <<<"$versions"; then
            echo "Expected a reachable vX.Y.Z tag." >&2
            exit 1
        fi
        section "$tag"
        ;;
    rebuild)
        output=$(mktemp ./CHANGELOG.md.XXXXXX)
        trap 'rm -f "$output"' EXIT
        {
            printf '# Changelog\n\n## Unreleased\n\n'
            entries HEAD "$(printf '%s\n' "$versions" | sed -n '1p')"
            while IFS= read -r tag; do
                [[ -n $tag ]] || continue
                printf '\n## %s\n\n' "$tag"
                section "$tag"
            done <<<"$versions"
        } > "$output"
        chmod 644 "$output"
        mv "$output" CHANGELOG.md
        ;;
    *) echo 'Usage: changelog.sh [rebuild | section vX.Y.Z]' >&2; exit 1 ;;
esac
