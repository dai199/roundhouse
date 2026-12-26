#!/bin/bash
# ar/fetch.sh RUN OUT : each job's log of a fork.sh run in OUT, a line of counts for each, and the total
rm -rf "$2"; mkdir -p "$2"; gh run view $1 --repo dai199/roundhouse --json jobs -q '.jobs[]|"\(.databaseId):\(.name|gsub("[^A-Za-z_]";""))"' > "$2.jobs"
while read -r l; do gh api --allow-escape-sequences repos/dai199/roundhouse/actions/jobs/${l%%:*}/logs | sed 's/\x1b\[[0-9;]*m//g' | cut -c30- > "$2/${l#*:}.txt"; done < "$2.jobs"
for f in "$2"/*.txt; do c=$(grep -aE '^\{"' $f | grep -a '"same"' | head -1); echo "$(basename $f .txt): ${c:-DID NOT COMPARE}"; [ -n "$c" ] || sed -n '/^=====/,/^=====$/p' $f | head -7 | cut -c1-260; done | tee "$2.sum"
ruby -e 'h=Hash.new(0); File.read(ARGV[0]).scan(/"(same|DIFFERS|reported|rails side did not run)" => (\d+)/){|k,v| h[k]+=v.to_i}; p h, h.values.sum' "$2.sum"
