"""Counts every account's stats again from all of the game history in S3.

The nightly job only adds new days. Run this after an environment rebuild, or when a new achievement needs
past games:

    mise run analytics:backfill stage --dry-run
    mise run analytics:backfill stage

It covers history up to two days ago. The game's own rows cover the rest, so it can run while people play.
"""

import argparse
import json
import sys

import boto3
from botocore.config import Config

FUNCTIONS = {'production': 'DeathDiceAnalytics-Replay', 'stage': 'DeathDiceStageAnalytics-Replay'}


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('--env', choices=FUNCTIONS, required=True)
    parser.add_argument('--dry-run', action='store_true', help='print the counts and save nothing')
    args = parser.parse_args()

    # It can take minutes, and a retry would start a second one
    config = Config(read_timeout=900, retries={'total_max_attempts': 1})
    response = boto3.client('lambda', config=config).invoke(
        FunctionName=FUNCTIONS[args.env],
        Payload=json.dumps({'mode': 'full', 'dry_run': args.dry_run}),
    )
    report = json.loads(response['Payload'].read())
    if 'FunctionError' in response:
        sys.exit(f'The replay failed: {report}')
    if args.dry_run:
        print(json.dumps(report['counts'], indent=2, sort_keys=True))
    days = report['days']
    span = f'{days[0]} to {days[-1]}' if days else 'no history'
    done = 'Counted, saving nothing' if args.dry_run else 'Saved'
    print(f'{done}: {len(report["counts"])} accounts, {len(days)} days ({span})', file=sys.stderr)


if __name__ == '__main__':
    main()
