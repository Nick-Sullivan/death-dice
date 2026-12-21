from unittest.mock import MagicMock, patch

import get_statistics


def event(claims=None, body='{"account_id": "someone-else"}'):
    context = {'authorizer': {'claims': claims}} if claims is not None else {}
    return {'body': body, 'requestContext': context}


def cached(*values):
    return {'Items': [{'value': {'S': v}} for v in values]}


@patch('get_statistics.boto3')
def test_reads_the_token_account_not_the_body(boto3, monkeypatch):
    monkeypatch.setenv('RESULT_CACHE_TABLE_NAME', 'Cache')
    client = MagicMock()
    client.query.return_value = cached(
        '{"account_id": "me", "date_id": "2026-12-01", "rounds_played": "3"}',
        '{"account_id": "me", "date_id": "2026-12-02", "rounds_played": "4"}',
    )
    boto3.Session.return_value.client.return_value = client

    response = get_statistics.get_statistics(event(claims={'sub': 'me'}), None)

    assert response['statusCode'] == 200
    assert response['body'] == '{"rounds_played": 7}'
    kwargs = client.query.call_args.kwargs
    assert kwargs['ExpressionAttributeValues'] == {':account_id': {'S': 'me'}}


@patch('get_statistics.boto3')
def test_refuses_a_call_without_an_authorizer(boto3):
    for e in [event(), event(claims={}), {'requestContext': None}]:
        assert get_statistics.get_statistics(e, None)['statusCode'] == 401
    boto3.Session.assert_not_called()
