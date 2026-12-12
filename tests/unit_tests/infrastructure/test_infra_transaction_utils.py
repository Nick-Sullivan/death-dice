from unittest.mock import patch

import pytest
from botocore.exceptions import ClientError
from domain_services.transaction_utils import concurrency_retry


@concurrency_retry
def fake_concurrency_function(a_list):
    a_list.append('call')  # count iterations with mutable argument

    if len(a_list) < 3:
        raise ClientError(
            error_response={'Error': {'Code': 'TransactionCanceledException'}},
            operation_name='operation_name',
        )
    else:
        raise Exception('Some other exception')


def test_concurrency_retry():
    """Three concurrency exceptions, one other exception"""
    a_list = []
    with pytest.raises(Exception):
        fake_concurrency_function(a_list)
    assert len(a_list) == 3


@pytest.fixture(autouse=True)
def no_sleep():
    with patch('domain_services.transaction_utils.time.sleep') as sleep:
        yield sleep


def test_concurrency_retry_backs_off_between_attempts(no_sleep):
    a_list = []
    with pytest.raises(Exception):
        fake_concurrency_function(a_list)
    assert no_sleep.call_count == 2  # one wait after each of the two conflicts
