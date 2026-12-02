#!/usr/bin/env bash
# Upload posts and static assets to S3. Posts go live immediately, no rebuild needed.
set -euo pipefail
cd "$(dirname "$0")"

PROFILE=personal
REGION=ap-south-1
STACK=blog

BUCKET=$(aws cloudformation describe-stacks --stack-name "$STACK" --profile "$PROFILE" --region "$REGION" \
  --query "Stacks[0].Outputs[?OutputKey=='StaticBucketName'].OutputValue" --output text)

aws s3 sync markdown/ "s3://$BUCKET/posts/" --delete --exclude "*" --include "*.md" --profile "$PROFILE"
aws s3 sync static/ "s3://$BUCKET/static/" --delete --exclude .gitkeep --profile "$PROFILE"
