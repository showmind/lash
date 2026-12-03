#!/usr/bin/env bash
# lash 远程建仓与首次推送
#
# 前置：已执行 `gh auth login` 并登录成功。
# 用法：在 lash/ 目录下执行 `bash scripts/publish.sh [owner]`
#   不传 owner 则使用当前登录账号。

set -euo pipefail

REPO_NAME="lash"
VISIBILITY="public"
DESC="lash — Lucid Agent SHell. A shell for the agent era: machine-generatable, statically verifiable, structured values, capability-constrained, identical on Windows/macOS/Linux."
OWNER="${1:-}"

if ! gh auth status >/dev/null 2>&1; then
  echo "错误：gh 未登录。请先运行 gh auth login" >&2
  exit 1
fi

if [ ! -d .git ]; then
  echo "错误：当前目录不是 git 仓库，请在 lash/ 下执行" >&2
  exit 1
fi

if git remote get-url origin >/dev/null 2>&1; then
  echo "origin 已存在：$(git remote get-url origin)"
  echo "如需推送，直接执行： git push -u origin main"
  exit 0
fi

if [ -n "$OWNER" ]; then
  FULL_NAME="${OWNER}/${REPO_NAME}"
else
  FULL_NAME="${REPO_NAME}"
fi

echo "==> 创建仓库 ${FULL_NAME}（${VISIBILITY}）"
gh repo create "$FULL_NAME" \
  --"$VISIBILITY" \
  --description "$DESC" \
  --source . \
  --remote origin

echo "==> 推送 main"
git push -u origin main

echo "==> 完成：$(gh repo view "$FULL_NAME" --json url -q .url)"
