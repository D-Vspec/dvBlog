#!/usr/bin/env bash
# Upload posts and static assets to S3. Posts go live immediately, no rebuild needed.
set -euo pipefail
cd "$(dirname "$0")"

# Locally use the personal profile; in CI (GitHub Actions sets CI=true) credentials come from the environment.
[ -n "${CI:-}" ] || export AWS_PROFILE=personal
REGION=ap-south-1
STACK=blog

BUCKET=$(aws cloudformation describe-stacks --stack-name "$STACK" --region "$REGION" \
  --query "Stacks[0].Outputs[?OutputKey=='StaticBucketName'].OutputValue" --output text)

aws s3 sync markdown/ "s3://$BUCKET/posts/" --delete --exclude "*" --include "*.md"
aws s3 sync static/ "s3://$BUCKET/static/" --delete --exclude .gitkeep
