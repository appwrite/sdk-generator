import XCTest
import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
import Appwrite
import AppwriteModels
import AppwriteEnums
import JSONCodable
import NIO

class Tests: XCTestCase {

    override func setUp() {
        super.setUp()
        print("Test Started")
    }

    override func tearDown() {
        super.tearDown()
    }

    func test() async throws {
        do {
        let client = Client()
            .setProject("123456")
            .addHeader(key: "Origin", value: "http://localhost")
            .setSelfSigned()
        let sdkHeaders = client.getHeaders()
        print("x-sdk-name: \(sdkHeaders["x-sdk-name"] ?? "nil"); x-sdk-platform: \(sdkHeaders["x-sdk-platform"] ?? "nil"); x-sdk-language: \(sdkHeaders["x-sdk-language"] ?? "nil"); x-sdk-version: \(sdkHeaders["x-sdk-version"] ?? "nil")")

        // Ping pong test
        let ping = try await client.ping()
        let pingResult = parse(from: ping)!
        print(pingResult)

        // reset project
        client.setProject("console")

        let foo = Foo(client)
        let bar = Bar(client)
        let general = General(client)

        var mock: Mock

        // Foo Tests
        mock = try await foo.get(x: "string", y: 123, z: ["string in array"])
        print(mock.result)

        mock = try await foo.post(x: "string", y: 123, z: ["string in array"])
        print(mock.result)

        mock = try await foo.put(x: "string", y: 123, z: ["string in array"])
        print(mock.result)

        mock = try await foo.patch(x: "string", y: 123, z: ["string in array"])
        print(mock.result)

        mock = try await foo.delete(x: "string", y: 123, z: ["string in array"])
        print(mock.result)


        // Bar Tests
        mock = try await bar.get(required: "string", default: 123, z: ["string in array"])
        print(mock.result)

        mock = try await bar.post(required: "string", default: 123, z: ["string in array"])
        print(mock.result)

        mock = try await bar.put(required: "string", default: 123, z: ["string in array"])
        print(mock.result)

        mock = try await bar.patch(required: "string", default: 123, z: ["string in array"])
        print(mock.result)

        mock = try await bar.delete(required: "string", default: 123, z: ["string in array"])
        print(mock.result)


        // General Tests
        // A redirect is reported as an error, not followed with the API key.
        do {
            _ = try await general.redirect()
            XCTFail("A redirect was followed")
        } catch let error as AppwriteError {
            print("\(error.code ?? 0):\(error.message)")
        }

        // The client keeps no cookies: neither the one set-cookie sets nor one left in the
        // process-wide defaults for the endpoint's host is sent back.
        print(try await general.setCookie().result)
        // The mock reads cookie names lowercased, as Swoole stores them.
        UserDefaults.standard.set(["cookiename=cookieValue"], forKey: "mockapi")
        do {
            _ = try await general.getCookie()
            XCTFail("A stored cookie was sent")
        } catch let error as AppwriteError {
            print(error.message)
        }
        UserDefaults.standard.removeObject(forKey: "mockapi")

        for (id, plain) in [("", "0"), ("0", "")] {
            do {
                _ = try await general.validatePath(plain: plain, id: id)
                XCTFail("Empty path parameter was accepted")
            } catch let error as AppwriteError {
                print(error.message)
            }
        }
        print(try await general.validatePath(plain: "0", id: "0").result)
        print(try await general.validatePath(plain: "0", id: nil).result)
        // The mock routes are registered at the encoded paths, so each call only reaches
        // its route if the ID is escaped as one segment.
        print(try await general.getPath(pathId: "grant/special&id").result)
        print(try await general.getPath(pathId: "../grant?special=id#x y%").result)
        print(try await general.getPath(pathId: "unique()").result)
        for id in [".", ".."] {
            do {
                _ = try await general.getPath(pathId: id)
                XCTFail("Dot path segment was accepted")
            } catch let error as AppwriteError {
                print(error.message)
            }
        }
        print(try await general.getQuery(value: "a&b+c#d=e%f", values: ["a&b", "c+d#e"]).result)

        let zone: String = try await Plaintext(client).getZone()
        print(zone)
        let mixed: Mock = try await general.getMixed()
        print(mixed.result)
        let plaintext = Plaintext(client)
        var imported: String = try await plaintext.importZone(records: "www 3600 IN A 192.0.2.1")
        print(imported)
        let zoneFile = InputFile.fromPath("\(FileManager.default.currentDirectoryPath)/../../../resources/file.png")
        imported = try await plaintext.importZone(records: "www 3600 IN A 192.0.2.1", zone: zoneFile)
        print(imported)

        let union = try await general.getUnion(type: "shared") as! AppwriteModels.UnionMock
        print(union.result)

        let message = "conversation without a required file"
        mock = try await general.optionalUpload(message: message)
        print(mock.result)

        let attachment = InputFile.fromPath("\(FileManager.default.currentDirectoryPath)/../../../resources/file.png")
        mock = try await general.optionalUpload(message: message, attachment: attachment)
        print(mock.result)

        mock = try await general.optionalUpload(message: message, metadata: ["source": "sdk", "uri": "café"])
        print(mock.result)
        mock = try await general.optionalUpload(message: message, attachment: attachment, metadata: ["source": "sdk", "uri": "café"])
        print(mock.result)

        do {
            var file = InputFile.fromPath("\(FileManager.default.currentDirectoryPath)/../../../resources/file.png")
            mock = try await general.upload(x: "string", y: 123, z: ["string in array"], file: file, onProgress: nil)
            print(mock.result)
        } catch {
            print(error.localizedDescription)
        }

        do {
            var file = InputFile.fromPath("\(FileManager.default.currentDirectoryPath)/../../../resources/large_file.mp4")
            mock = try await general.upload(x: "string", y: 123, z: ["string in array"], file: file, onProgress: nil)
            print(mock.result)
        } catch {
            print(error.localizedDescription)
        }

        do {
            var url = URL(fileURLWithPath: "\(FileManager.default.currentDirectoryPath)/../../../resources/file.png")
            var buffer = ByteBuffer(bytes: try! Data(contentsOf: url))
            var file = InputFile.fromBuffer(buffer, filename: "file.png", mimeType: "image/png")
            mock = try await general.upload(x: "string", y: 123, z: ["string in array"], file: file, onProgress: nil)
            print(mock.result)
        } catch {
            print(error.localizedDescription)
        }

        do {
            var url = URL(fileURLWithPath: "\(FileManager.default.currentDirectoryPath)/../../../resources/large_file.mp4")
            var buffer = ByteBuffer(bytes: try! Data(contentsOf: url))
            var file = InputFile.fromBuffer(buffer, filename: "large_file.mp4", mimeType: "video/mp4")
            mock = try await general.upload(x: "string", y: 123, z: ["string in array"], file: file, onProgress: nil)
            print(mock.result)
        } catch {
            print(error.localizedDescription)
        }

        do {
            let file = InputFile.fromData(Data(count: 5 * 1024 * 1024), filename: "boundary.bin", mimeType: "application/octet-stream")
            mock = try await general.upload(x: "string", y: 123, z: ["string in array"], file: file, onProgress: nil)
            print(mock.result)
        } catch {
            print(error.localizedDescription)
        }

        let profile = try await general.uploadGeneric(file: InputFile.fromPath("\(FileManager.default.currentDirectoryPath)/../../../resources/file.png"))
        print(profile.prefs.data["result"]?.value as? String ?? "")

        var downloaded = try await general.download()
        print(downloaded.readString(length: downloaded.readableBytes) ?? "")

        mock = try await general.xenum(mockType: .first)
        print(mock.result)

        // Request model tests
        mock = try await general.createPlayer(player: Player(id: "player1", name: "John Doe", score: 100))
        print(mock.result)

        mock = try await general.createPlayers(players: [
            Player(id: "player1", name: "John Doe", score: 100),
            Player(id: "player2", name: "Jane Doe", score: 200)
        ])
        print(mock.result)

        mock = try await general.createDocuments(documents: [
            AnyCodable(["$id": "one", "title": "hello"]),
            AnyCodable(["$id": "two", "title": "world"])
        ])
        print(mock.result)

        let preset = try await general.getPreset()
        print("preset: name=\(preset.name), count=\(preset.count), enabled=\(preset.enabled)")
        for item in try await general.listPresets().presets {
            print("preset: name=\(item.name), count=\(item.count), enabled=\(item.enabled)")
        }
        print("empty presets: \(try await general.listEmptyPresets().presets.count)")
        print("preset verified: \(preset.verified.map { String($0) } ?? "null")")
        print("preset metadata: \(preset.metadata == nil ? "null" : "set")")
        print("preset scopes: \((preset.scopes ?? []).map { $0.rawValue }.joined(separator: ","))")

        do {
            try await general.error400()
        } catch let error as AppwriteError {
            print(error.message)
            print(error.response)
        }

        do {
            try await general.error500()
        } catch let error as AppwriteError {
            print(error.message)
            print(error.response)
        }

        do {
            try await general.error502()
        } catch let error as AppwriteError {
            print(error.message)
            print(error.response)
        }

        // Streams
        let streams = Streams(client)
        let describe: (StreamEvent) -> String = { event in
            event.name == "result"
                ? Mock.from(map: event.data).result
                : "\(event.name):\(event.data["label"] ?? event.data["data"] ?? "")"
        }

        for try await event in streams.create(mode: "events") {
            print(describe(event))
        }

        do {
            for try await event in streams.create(mode: "error") {
                print(describe(event))
            }
        } catch let error as AppwriteError {
            print("\(error.message):\(error.code ?? 0):\(error.type ?? "")")
        }

        do {
            for try await event in streams.create(mode: "refused") {
                print(describe(event))
            }
        } catch let error as AppwriteError {
            print("\(error.message):\(error.code ?? 0)")
        }

        let endless = streams.create(mode: "endless")
        for try await event in endless {
            print(describe(event))
            break
        }
        print(try await streams.getClosed().result)
        withExtendedLifetime(endless) {}

        // Cancelled while the loop waits for an event that never comes.
        let quiet = Task {
            for try await event in streams.create(mode: "quiet") {
                print(describe(event))
            }
        }
        try await Task.sleep(nanoseconds: 1_000_000_000)
        quiet.cancel()
        _ = await quiet.result
        print(try await streams.getClosed().result)

        do {
            for try await event in streams.create(mode: "dropped") {
                print(describe(event))
            }
        } catch {
            print("STREAM_DROPPED:passed")
        }

        try! await general.empty()

        let url = try? await general.oauth2(
            clientId: "clientId",
            scopes: ["test"],
            state: "123456",
            success: "https://localhost",
            failure: "https://localhost"
        )
        print(url!)

        // Query helper tests
        print(Query.equal("type", value: MockType.first))
        print(Query.equal("type", value: [MockType.first, MockType.second]))
        print(Query.equal("released", value: [true]))
        print(Query.equal("title", value: ["Spiderman", "Dr. Strange"]))
        print(Query.notEqual("title", value: "Spiderman"))
        print(Query.notEqual("statusCode", value: [200, 201]))
        print(Query.lessThan("releasedYear", value: 1990))
        print(Query.greaterThan("releasedYear", value: 1990))
        print(Query.search("name", value: "john"))
        print(Query.isNull("name"))
        print(Query.isNotNull("name"))
        print(Query.between("age", start: 50, end: 100))
        print(Query.between("age", start: 50.5, end: 100.5))
        print(Query.between("name", start: "Anna", end: "Brad"))
        print(Query.startsWith("name", value: "Ann"))
        print(Query.endsWith("name", value: "nne"))
        print(Query.select(["name", "age"]))
        print(Query.orderAsc("title"))
        print(Query.orderDesc("title"))
        print(Query.orderRandom())
        print(Query.cursorAfter("my_movie_id"))
        print(Query.cursorBefore("my_movie_id"))
        print(Query.limit(50))
        print(Query.offset(20))
        print(Query.contains("title", value: "Spider"))
        print(Query.contains("labels", value: "first"))
        print(Query.containsAny("labels", value: ["first", "second"]))
        print(Query.containsAll("labels", value: ["first", "second"]))

        // New query methods
        print(Query.notContains("title", value: "Spider"))
        print(Query.notSearch("name", value: "john"))
        print(Query.notBetween("age", start: 50, end: 100))
        print(Query.notStartsWith("name", value: "Ann"))
        print(Query.notEndsWith("name", value: "nne"))
        print(Query.createdBefore("2023-01-01"))
        print(Query.createdAfter("2023-01-01"))
        print(Query.createdBetween("2023-01-01", "2023-12-31"))
        print(Query.updatedBefore("2023-01-01"))
        print(Query.updatedAfter("2023-01-01"))
        print(Query.updatedBetween("2023-01-01", "2023-12-31"))

        // Spatial Distance query tests
        print(Query.distanceEqual("location", values: [[40.7128, -74], [40.7128, -74]], distance: 1000))
        print(Query.distanceEqual("location", values: [40.7128, -74], distance: 1000, meters: true))
        print(Query.distanceNotEqual("location", values: [40.7128, -74], distance: 1000))
        print(Query.distanceNotEqual("location", values: [40.7128, -74], distance: 1000, meters: true))
        print(Query.distanceGreaterThan("location", values: [40.7128, -74], distance: 1000))
        print(Query.distanceGreaterThan("location", values: [40.7128, -74], distance: 1000, meters: true))
        print(Query.distanceLessThan("location", values: [40.7128, -74], distance: 1000))
        print(Query.distanceLessThan("location", values: [40.7128, -74], distance: 1000, meters: true))
        print(Query.vectorDot("embedding", vector: [0.1, 0.2, 0.3]))
        print(Query.vectorCosine("embedding", vector: [0.1, 0.2, 0.3]))
        print(Query.vectorEuclidean("embedding", vector: [0.1, 0.2, 0.3]))

        // Spatial query tests
        print(Query.intersects("location", values: [40.7128, -74]))
        print(Query.notIntersects("location", values: [40.7128, -74]))
        print(Query.crosses("location", values: [40.7128, -74]))
        print(Query.notCrosses("location", values: [40.7128, -74]))
        print(Query.overlaps("location", values: [40.7128, -74]))
        print(Query.notOverlaps("location", values: [40.7128, -74]))
        print(Query.touches("location", values: [40.7128, -74]))
        print(Query.notTouches("location", values: [40.7128, -74]))
        print(Query.contains("location", value: [[40.7128, -74],[40.7128, -74]]))
        print(Query.notContains("location", value: [[40.7128, -74],[40.7128, -74]]))
        print(Query.equal("location", value: [[40.7128, -74],[40.7128, -74]]))
        print(Query.notEqual("location", value: [[40.7128, -74],[40.7128, -74]]))

        print(Query.or(
            [Query.equal("released", value: true), Query.lessThan("releasedYear", value: 1990)]
        ))
        print(Query.and(
            [Query.equal("released", value: false), Query.greaterThan("releasedYear", value: 2015)]
        ))

        // regex, exists, notExists, elemMatch
        print(Query.regex("name", pattern: "pattern.*"))
        print(Query.exists(["attr1", "attr2"]))
        print(Query.notExists(["attr1", "attr2"]))
        print(Query.elemMatch("friends", queries: [
            Query.equal("name", value: "Alice"),
            Query.greaterThan("age", value: 18)
        ]))
        print(Query.relationship("comments", queries: [
            Query.equal("approved", value: true),
            Query.limit(2)
        ]))
        let transportQueries: [String] = [
            Query.count("*", alias: "total"),
            Query.join("orders", left: "$id", right: "customerId"),
            Query.groupBy(["status"]),
            Query.distinct(),
            Query.covers("location", values: [1, 2]),
            Query.countDistinct("year", alias: "uniqueYears"),
            Query.sum("price", alias: "total"),
            Query.avg("price", alias: "avgPrice"),
            Query.min("price", alias: "lowest"),
            Query.max("price", alias: "highest"),
            Query.stddev("price", alias: "sd"),
            Query.stddevPop("price", alias: "sdp"),
            Query.stddevSamp("price", alias: "sds"),
            Query.variance("price", alias: "var"),
            Query.varPop("price", alias: "vp"),
            Query.varSamp("price", alias: "vs"),
            Query.bitAnd("flags", alias: "band"),
            Query.bitOr("flags", alias: "bor"),
            Query.bitXor("flags", alias: "bxor"),
            Query.having([Query.greaterThan("total", value: 1)]),
            Query.leftJoin("orders", left: "$id", right: "customerId", operator: "=", alias: "ord"),
            Query.rightJoin("orders", left: "$id", right: "customerId"),
            Query.fullOuterJoin("orders", left: "$id", right: "customerId"),
            Query.crossJoin("orders", alias: "ord"),
            Query.on("$id", "customerId"),
            Query.leftJoin("orders", alias: "ord", on: [
                Query.on("$id", "customerId"),
                Query.equal("ord.status", value: "paid"),
            ]),
            Query.notCovers("location", values: [1, 2]),
            Query.spatialEquals("location", values: [1, 2]),
            Query.notSpatialEquals("location", values: [1, 2]),
        ]
        let queryTransport = try await general.listRows(
            queries: transportQueries + Query.page(2, perPage: 10) + Query.builder().limit(1).build()
        )
        print(queryTransport.result)

        // Permission & Role helper tests
        print(Permission.read(Role.any()))
        print(Permission.write(Role.user(ID.custom("userid"))))
        print(Permission.create(Role.users()))
        print(Permission.update(Role.guests()))
        print(Permission.delete(Role.team("teamId", "owner")))
        print(Permission.delete(Role.team("teamId")))
        print(Permission.create(Role.member("memberId")))
        print(Permission.update(Role.users("verified")))
        print(Permission.update(Role.user(ID.custom("userid"), "unverified")))
        print(Permission.create(Role.label("admin")))

        // ID helper tests
        print(ID.unique())
        print(ID.custom("custom_id"))

        // Topic helper tests
        print(try Topic.path(["user", "123", "notification"]).toString())
        print(try Topic.path(["org", "42", "user", "123"]).path(["notification"]).toString())
        let topicCases: [(String, [String])] = [
            ("empty path", []),
            ("empty level", ["user", ""]),
            ("slash", ["user/123"]),
            ("plus", ["user", "a+b"]),
            ("hash", ["user", "#"]),
            ("nul", ["user", "a\u{0}b"]),
        ]
        for (name, levels) in topicCases {
            do {
                _ = try Topic.path(levels)
                print("Topic \(name):failed")
            } catch {
                print("Topic \(name):passed")
            }
        }

        // Operator helper tests
        print(Operator.increment(1))
        print(Operator.increment(5, max: 100))
        print(Operator.decrement(1))
        print(Operator.decrement(3, min: 0))
        print(Operator.multiply(2))
        print(Operator.multiply(3, max: 1000))
        print(Operator.divide(2))
        print(Operator.divide(4, min: 1))
        print(Operator.modulo(5))
        print(Operator.power(2))
        print(Operator.power(3, max: 100))
        print(Operator.arrayAppend(["item1", "item2"]))
        print(Operator.arrayPrepend(["first", "second"]))
        print(Operator.arrayInsert(0, value: "newItem"))
        print(Operator.arrayRemove("oldItem"))
        print(Operator.arrayUnique())
        print(Operator.arrayIntersect(["a", "b", "c"]))
        print(Operator.arrayDiff(["x", "y"]))
        print(Operator.arrayFilter(Condition.equal, value: "test"))
        print(Operator.stringConcat("suffix"))
        print(Operator.stringReplace("old", "new"))
        print(Operator.toggle())
        print(Operator.dateAddDays(7))
        print(Operator.dateSubDays(3))
        print(Operator.dateSetNow())

        mock = try await general.headers()
        print(mock.result)
        } catch {
            print(error.localizedDescription)
        }
        print("Test Ended")
    }

    func parse(from json: String) -> String? {
        if let data = json.data(using: .utf8),
           let jsonObject = try? JSONSerialization.jsonObject(with: data, options: []) as? [String: Any],
           let result = jsonObject["result"] as? String {
            return result
        }
        return nil
    }
}
