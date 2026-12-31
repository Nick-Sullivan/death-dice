from unittest.mock import MagicMock

import pytest
from sqs_interactor import SqsInteractor


@pytest.fixture
def sqs(monkeypatch):
    monkeypatch.setenv('QUEUE_URL', 'queue')
    return MagicMock()


def test_a_refused_message_raises_so_the_batch_is_retried(sqs):
    sqs.send_message_batch.side_effect = [{'Successful': []}, {'Failed': [{'Id': '12', 'Code': 'InternalError'}]}]
    with pytest.raises(RuntimeError, match='refused 1 messages'):
        SqsInteractor(sqs).send_messages([{'eventID': str(i)} for i in range(15)])


def test_messages_that_all_went_dont_raise(sqs):
    sqs.send_message_batch.return_value = {'Successful': [{'Id': '1'}]}
    SqsInteractor(sqs).send_messages([{'eventID': '1'}])
    assert sqs.send_message_batch.call_args.kwargs['Entries'] == [{'Id': '1', 'MessageBody': '{"eventID": "1"}'}]


def test_it_waits_for_messages_and_reads_until_there_are_none(sqs):
    message = {'MessageId': 'm', 'ReceiptHandle': 'r'}
    sqs.receive_message.side_effect = [{'Messages': [message]}, {'Messages': [message]}, {}]
    assert len(SqsInteractor(sqs).get_messages()) == 2
    for call in sqs.receive_message.call_args_list:
        assert call.kwargs['WaitTimeSeconds'] > 0, 'a short poll can be empty when the queue is not'
