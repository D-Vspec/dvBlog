#!/usr/bin/env bash
# Build the Lambda, deploy the stack, then upload posts and static assets (publish.sh).
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH" # use rustup toolchain (has the arm64 target), not /usr/bin/cargo

# Locally use the personal profile; in CI (GitHub Actions sets CI=true) credentials come from the environment.
[ -n "${CI:-}" ] || export AWS_PROFILE=personal
REGION=ap-south-1
STACK=blog
DOMAIN=dvblogs.com
CERT_ARN=arn:aws:acm:us-east-1:851725597607:certificate/b05fb5d7-8ee4-4245-9256-e3f3943d2ea3 # must be us-east-1 for CloudFront

cargo lambda build --release --arm64 --output-format zip --include frontend
sam deploy --stack-name "$STACK" --region "$REGION" --resolve-s3 --capabilities CAPABILITY_IAM \
  --no-fail-on-empty-changeset \
  --parameter-overrides DomainName="$DOMAIN" CertificateArn="$CERT_ARN"

./publish.sh

aws cloudformation describe-stacks --stack-name "$STACK" --region "$REGION" \
  --query "Stacks[0].Outputs[].[OutputKey,OutputValue]" --output table
