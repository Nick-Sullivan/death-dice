"""Which session a websocket request acts for.

Always the session bound to the request's connection: a sessionId in the request body is
ignored, because anyone can type someone else's id, but only the holder of a connection can
send from it. (setSession is the exception: proving you hold a session id is its whole job.)
"""

from domain_models.commands import LookupSessionIdCommand
from mediator import mediator

FORBIDDEN = {'statusCode': 403}


def connection_session_id(event) -> str | None:
    return mediator.send(LookupSessionIdCommand(event['requestContext']['connectionId']))
