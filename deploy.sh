#!/usr/bin/env bash
# Build the Lambda, deploy the stack, and sync static assets.
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH" # use rustup toolchain (has the arm64 target), not /usr/bin/cargo

PROFILE=personal
REGION=ap-south-1
STACK=blog
DOMAIN=dvblogs.com
CERT_ARN=arn:aws:acm:us-east-1:851725597607:certificate/b05fb5d7-8ee4-4245-9256-e3f3943d2ea3 # must be us-east-1 for CloudFront

cargo lambda build --release --arm64 --output-format zip --include markdown --include templates
sam deploy --stack-name "$STACK" --profile "$PROFILE" --region "$REGION" --resolve-s3 --capabilities CAPABILITY_IAM \
  --no-fail-on-empty-changeset \
  --parameter-overrides DomainName="$DOMAIN" CertificateArn="$CERT_ARN"

BUCKET=$(aws cloudformation describe-stacks --stack-name "$STACK" --profile "$PROFILE" --region "$REGION" \
  --query "Stacks[0].Outputs[?OutputKey=='StaticBucketName'].OutputValue" --output text)
aws s3 sync static/ "s3://$BUCKET/static/" --delete --exclude .gitkeep --profile "$PROFILE"

aws cloudformation describe-stacks --stack-name "$STACK" --profile "$PROFILE" --region "$REGION" \
  --query "Stacks[0].Outputs[].[OutputKey,OutputValue]" --output table
