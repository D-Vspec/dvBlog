#!/usr/bin/env bash
# Build the Lambda, deploy the stack, and sync static assets.
# First run: replace `sam deploy` below with `sam deploy --guided` once to create samconfig.toml.
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH" # use rustup toolchain (has the arm64 target), not /usr/bin/cargo

PROFILE=personal
REGION=ap-south-1
STACK=blog

cargo lambda build --release --arm64 --output-format zip --include markdown --include templates
sam deploy --stack-name "$STACK" --profile "$PROFILE" --region "$REGION" --resolve-s3 --capabilities CAPABILITY_IAM

BUCKET=$(aws cloudformation describe-stacks --stack-name "$STACK" --profile "$PROFILE" --region "$REGION" \
  --query "Stacks[0].Outputs[?OutputKey=='StaticBucketName'].OutputValue" --output text)
aws s3 sync static/ "s3://$BUCKET/static/" --delete --exclude .gitkeep --profile "$PROFILE"
