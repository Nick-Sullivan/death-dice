from dataclasses import dataclass
from typing import Optional

from domain_models.commands import LookupSessionIdCommand

from ...interfaces import IWebsocketConnectionStore


@dataclass
class LookupSessionIdHandler:
    """The session bound to a websocket connection.

    Requests act on this, never on a sessionId sent in the request body: anyone can type someone
    else's id, but only the client holding the connection can send from it.
    """

    websocket_connection_store: IWebsocketConnectionStore

    def handle(self, command: LookupSessionIdCommand) -> Optional[str]:
        try:
            return self.websocket_connection_store.get(command.connection_id).session_id or None
        except Exception:  # unknown connection (cloud and local stores raise differently)
            return None
