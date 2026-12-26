#!/bin/bash
# ar/fork.sh REF FILTER… : ar/run.sh, a job a filter, on the fork's CI with REF's own compiler (run inside a roundhouse checkout). Prints the run id; the log ends with the comparison and nothing else.
set -e
F=${RH_FIXTURE:-$HOME/workspace/rh-doc/fixtures/real-blog}; W=$(mktemp -d); trap 'git worktree remove --force "$W/t" 2>/dev/null; rm -rf "$W"' EXIT
git worktree add -q --detach "$W/t" "$1"; cd "$W/t"; mkdir -p focus
COPYFILE_DISABLE=1 tar --uid 0 --gid 0 --uname "" --gname "" --exclude log --exclude tmp --exclude storage --exclude .git --exclude node_modules --exclude '*.key' -czf focus/real-blog.tar.gz -C "$(dirname "$F")" real-blog
cp -R ~/workspace/rh-measure-out/rails-compiled focus/rc
shift; M=$(printf "'%s'," "$@")
cat > .github/workflows/focus.yml <<Y
name: focus
on:
  push:
    branches: ["focus/**"]
permissions:
  contents: read
jobs:
  rails:
    runs-on: ubuntu-latest
    timeout-minutes: 40
    strategy:
      fail-fast: false
      matrix:
        filter: [$M]
    steps:
      - uses: actions/checkout@v7
      - uses: ./.github/actions/setup-rust
      - uses: ruby/setup-ruby@v1
        with:
          ruby-version: "4.0.9"
      - run: |
          tar -xzf focus/real-blog.tar.gz -C fixtures; mkdir -p fixtures/real-blog/{log,tmp,storage}
          gem install --no-document rails -v 8.1.4
          gem install --no-document rails-html-sanitizer sqlite3 bcrypt rack
          git clone -q --depth 1 --branch v8.1.4 --filter=blob:none --sparse https://github.com/rails/rails "\$RUNNER_TEMP/rails"
          git -C "\$RUNNER_TEMP/rails" sparse-checkout set activerecord/test
      - run: cargo build --bin roundhouse
      - run: |
          export RAILS_DIR="\$RUNNER_TEMP/rails" RH_FIXTURE="\$PWD/fixtures/real-blog" TMPDIR="\$RUNNER_TEMP"
          bash focus/rc/ar/run.sh "\$PWD/target/debug/roundhouse" '\${{ matrix.filter }}' > out.txt 2>&1 || true
          tail -1 out.txt; echo =====; cat out.txt; echo =====; cat "\$RUNNER_TEMP/rc-ar/rails.err"; grep -q '"same" =>' out.txt
Y
git add -f focus .github/workflows/focus.yml; git commit -qm "Compare Active Record's own tests"; git push -qf fork HEAD:refs/heads/focus/rails-ar 2>&1 | grep -v remote || true; sleep 12
gh run list --repo dai199/roundhouse --branch focus/rails-ar --limit 1 --json databaseId -q '.[0]|"rails run \(.databaseId)"'
