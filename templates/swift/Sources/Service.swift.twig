open class Service {

    internal var client: Client

    public init(_ client: Client) {
        self.client = client
    }

    /// Returns the stream that `make` returns. An error thrown while making it is thrown to whoever reads
    /// the stream instead, so a stream method reports every error in one place.
    internal func stream(
        _ make: () throws -> EventStream
    ) -> EventStream {
        do {
            return try make()
        } catch {
            return EventStream { throw error }
        }
    }
}
