from typing import Iterator

from .stream_event import StreamEvent


class EventStream:
    """
    The events of a streamed response, each read as it arrives.

    The request is sent when the first event is read. The connection closes when the `for` loop
    or the `with` block that reads the stream ends for any reason, and when `close()` is called.
    """

    def __init__(self, read):
        self.closed = False
        self._response = None
        self._events = read(self)

    def __iter__(self) -> Iterator[StreamEvent]:
        # The loop owns this generator, so leaving the loop ends the stream even while it is
        # still held in a variable.
        try:
            yield from self._events
        finally:
            self.close()

    def __next__(self) -> StreamEvent:
        return next(self._events)

    def __enter__(self) -> 'EventStream':
        return self

    def __exit__(self, *_):
        self.close()

    def close(self) -> None:
        """
        Close the connection. Can be called from another thread, which ends the loop that reads the stream.
        A request the server has not answered yet ends once the server responds.
        """
        self.closed = True
        try:
            self._events.close()
        except ValueError:
            # Another thread is waiting for the next event. Shutting the connection down wakes it.
            shutdown = getattr(getattr(self._response, 'raw', None), 'shutdown', None)
            if shutdown is not None:
                shutdown()
