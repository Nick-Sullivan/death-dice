import json
from unittest.mock import MagicMock, patch

import get_statistics


def event(claims=None, body='{"account_id": "someone-else"}'):
    context = {'authorizer': {'claims': claims}} if claims is not None else {}
    return {'body': body, 'requestContext': context}


def ask(boto3, monkeypatch, found):
    monkeypatch.setenv('STATS_TABLE_NAME', 'Stats')
    client = MagicMock()
    client.get_item.return_value = found
    boto3.Session.return_value.client.return_value = client
    return client, get_statistics.get_statistics(event(claims={'sub': 'me'}), None)


@patch('get_statistics.boto3')
def test_reads_the_token_accounts_total_not_the_bodys(boto3, monkeypatch):
    # As game-core's Total is saved
    total = {'latest_processed_date': '2026-12-01', 'progress': {'counts': {'rounds_played': 7}, 'win_run': 2}}
    client, response = ask(boto3, monkeypatch, {'Item': {'value': {'S': json.dumps(total)}}})
    assert response == {'statusCode': 200, 'body': '{"rounds_played": 7}'}
    kwargs = client.get_item.call_args.kwargs
    assert kwargs == {'TableName': 'Stats', 'Key': {'account_id': {'S': 'me'}, 'sk': {'S': 'total'}}}


@patch('get_statistics.boto3')
def test_an_account_without_a_total_has_no_counts(boto3, monkeypatch):
    _, response = ask(boto3, monkeypatch, {})
    assert response == {'statusCode': 200, 'body': '{}'}


@patch('get_statistics.boto3')
def test_refuses_a_call_without_an_authorizer(boto3):
    for e in [event(), event(claims={}), {'requestContext': None}]:
        assert get_statistics.get_statistics(e, None)['statusCode'] == 401
    boto3.Session.assert_not_called()
