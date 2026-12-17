package io.appwrite

import com.google.gson.Gson
import io.appwrite.Permission
import io.appwrite.Role
import io.appwrite.ID
import io.appwrite.Topic
import io.appwrite.Query
import io.appwrite.Operator
import io.appwrite.Condition
import io.appwrite.enums.MockType
import io.appwrite.exceptions.AppwriteException
import io.appwrite.extensions.fromJson
import io.appwrite.models.Error
import io.appwrite.models.InputFile
import io.appwrite.models.Mock
import io.appwrite.models.Player
import io.appwrite.models.StreamEvent
import io.appwrite.services.Bar
import io.appwrite.services.Foo
import io.appwrite.services.General
import io.appwrite.services.Plaintext
import io.appwrite.services.Streams
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeoutOrNull
import okhttp3.MultipartBody
import okhttp3.Response
import okio.Buffer
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.io.File
import java.io.IOException
import java.nio.file.Files
import java.nio.file.Paths
import java.util.concurrent.TimeUnit

class ServiceTest {

    private val filename: String = "result.txt"

    @Before
    fun setUp() {
        Files.deleteIfExists(Paths.get(filename))
        writeToFile("Test Started")
    }

    @Test
    @Throws(IOException::class)
    fun test() {
        val client = Client()
            .setProject("123456")
            .addHeader("Origin", "http://localhost")
            .setSelfSigned(true)
        val sdkHeaders = client.getHeaders()

        writeToFile("x-sdk-name: ${sdkHeaders["x-sdk-name"]}; x-sdk-platform: ${sdkHeaders["x-sdk-platform"]}; x-sdk-language: ${sdkHeaders["x-sdk-language"]}; x-sdk-version: ${sdkHeaders["x-sdk-version"]}")

        runBlocking {
            val ping = client.ping()
            val pingResponse = parse(ping)
            writeToFile(pingResponse)
        }

        // reset project
        client.setProject("123456")

        val foo = Foo(client)
        val bar = Bar(client)
        val general = General(client)

        runBlocking {
            var mock: Mock

            val nullableMockMap = Mock.from(mapOf("result" to "Success")).toMap()
            check(nullableMockMap.keys.containsAll(setOf("optionalResult", "status", "relatedMock")))
            check(nullableMockMap["optionalResult"] == null)
            check(nullableMockMap["status"] == null)
            check(nullableMockMap["relatedMock"] == null)

            // Foo Tests
            mock = foo.get("string", 123, listOf("string in array"))
            writeToFile(mock.result)
            mock = foo.post("string", 123, listOf("string in array"))
            writeToFile(mock.result)
            mock = foo.put("string", 123, listOf("string in array"))
            writeToFile(mock.result)
            mock = foo.patch("string", 123, listOf("string in array"))
            writeToFile(mock.result)
            mock = foo.delete("string", 123, listOf("string in array"))
            writeToFile(mock.result)

            // Bar Tests
            mock = bar.get("string", 123, listOf("string in array"))
            writeToFile(mock.result)
            mock = bar.post("string", 123, listOf("string in array"))
            writeToFile(mock.result)
            mock = bar.put("string", 123, listOf("string in array"))
            writeToFile(mock.result)
            mock = bar.patch("string", 123, listOf("string in array"))
            writeToFile(mock.result)
            mock = bar.delete("string", 123, listOf("string in array"))
            writeToFile(mock.result)

            // General Tests
            // A redirect is reported as an error, not followed with the API key.
            try {
                general.redirect()
                error("A redirect was followed")
            } catch (e: AppwriteException) {
                writeToFile("${e.code}:${e.message}")
            }

            for ((id, plain) in listOf("" to "0", "0" to "")) {
                try {
                    general.validatePath(plain, id)
                    error("Empty path parameter was accepted")
                } catch (e: AppwriteException) {
                    writeToFile(e.message ?: "Missing exception message")
                }
            }
            writeToFile(general.validatePath("0", "0").result)
            writeToFile(general.validatePath("0", null).result)
            // The mock routes are registered at the encoded paths, so each call only reaches
            // its route if the ID is escaped as one segment.
            writeToFile(general.getPath("grant/special&id").result)
            writeToFile(general.getPath("../grant?special=id#x y%").result)
            writeToFile(general.getPath("unique()").result)
            for (id in listOf(".", "..")) {
                try {
                    general.getPath(id)
                    error("Dot path segment was accepted")
                } catch (e: AppwriteException) {
                    writeToFile(e.message ?: "Missing exception message")
                }
            }

            val zone: String = Plaintext(client).getZone()
            writeToFile(zone)
            writeToFile(general.getMixed().result)
            writeToFile(Plaintext(client).importZone("www 3600 IN A 192.0.2.1"))
            writeToFile(Plaintext(client).importZone("www 3600 IN A 192.0.2.1", InputFile.fromPath("../../../resources/file.png")))

            writeToFile((general.getUnion("shared") as io.appwrite.models.UnionMock).result)

            val message = "conversation without a required file"
            writeToFile(general.optionalUpload(message).result)
            writeToFile(general.optionalUpload(message, InputFile.fromPath("../../../resources/file.png")).result)
            writeToFile(general.optionalUpload(message, metadata = mapOf("source" to "sdk", "uri" to "café")).result)
            writeToFile(general.optionalUpload(message, InputFile.fromPath("../../../resources/file.png"), mapOf("source" to "sdk", "uri" to "café")).result)

            try {
                mock = general.upload("string", 123, listOf("string in array"), InputFile.fromPath("../../../resources/file.png"))
                writeToFile(mock.result)
            } catch (ex: Exception) {
                writeToFile(ex.toString())
            }
            try {
                mock = general.upload("string", 123, listOf("string in array"), InputFile.fromPath("../../../resources/large_file.mp4"))
                writeToFile(mock.result)
            } catch (ex: Exception) {
                writeToFile(ex.toString())
            }
            try {
                var bytes = File("../../../resources/file.png").readBytes()
                mock = general.upload("string", 123, listOf("string in array"), InputFile.fromBytes(bytes, "file.png", "image/png"))
                writeToFile(mock.result)
            } catch (ex: Exception) {
                writeToFile(ex.toString())
            }
            try {
                var bytes = File("../../../resources/large_file.mp4").readBytes()
                mock = general.upload("string", 123, listOf("string in array"), InputFile.fromBytes(bytes, "large_file.mp4", "video/mp4"))
                writeToFile(mock.result)
            } catch (ex: Exception) {
                writeToFile(ex.toString())
            }

            try {
                mock = general.upload("string", 123, listOf("string in array"), InputFile.fromBytes(ByteArray(5 * 1024 * 1024), "boundary.bin", "application/octet-stream"))
                writeToFile(mock.result)
            } catch (ex: Exception) {
                writeToFile(ex.toString())
            }
            try {
                mock = general.uploadWithId("newfileid", InputFile.fromPath("../../../resources/large_file.mp4"))
                writeToFile(mock.result)
            } catch (ex: Exception) {
                writeToFile(ex.toString())
            }

            val profile = general.uploadGeneric(InputFile.fromPath("../../../resources/file.png"))
            writeToFile(profile.prefs.data["result"] as String)

            writeToFile(String(general.download()))

            mock = general.enum(MockType.FIRST)
            writeToFile(mock.result)

            // Request model tests
            mock = general.createPlayer(Player(id = "player1", name = "John Doe", score = 100))
            writeToFile(mock.result)

            mock = general.createPlayers(listOf(
                Player(id = "player1", name = "John Doe", score = 100),
                Player(id = "player2", name = "Jane Doe", score = 200)
            ))
            writeToFile(mock.result)

            val preset = general.getPreset()
            writeToFile("preset: name=${preset.name}, count=${preset.count}, enabled=${preset.enabled}")
            general.listPresets().presets.forEach {
                writeToFile("preset: name=${it.name}, count=${it.count}, enabled=${it.enabled}")
            }
            writeToFile("empty presets: ${general.listEmptyPresets().presets.size}")
            writeToFile("preset verified: ${preset.verified}")
            writeToFile("preset scopes: ${preset.scopes?.joinToString(",") { it.value } ?: ""}")

            try {
                general.error400()
            } catch (e: AppwriteException) {
                writeToFile(e.message)
                writeToFile(e.response)
            }

            try {
                general.error500()
            } catch (e: AppwriteException) {
                writeToFile(e.message)
                writeToFile(e.response)
            }

            try {
                general.error502()
            } catch (e: AppwriteException) {
                writeToFile(e.message)
                writeToFile(e.response)
            }

            // Streams
            val streams = Streams(client)
            val describe = { event: StreamEvent ->
                if (event.name == "result") {
                    Mock.from(event.data).result
                } else {
                    "${event.name}:${event.data["label"] ?: event.data["data"]}"
                }
            }

            // The stream pauses for longer than these timeouts, which must not end it.
            val http = client.http
            client.http = http.newBuilder()
                .readTimeout(1, TimeUnit.SECONDS)
                .callTimeout(1, TimeUnit.SECONDS)
                .build()
            val names = mutableListOf<String>()
            streams.create("events").collect {
                names.add(it.name)
                writeToFile(describe(it))
            }
            client.http = http

            // Java cannot suspend, so it collects the same stream through a callback.
            check(JavaInterop.stream(streams.create("events")) == names)

            try {
                streams.create("error").collect { writeToFile(describe(it)) }
            } catch (e: AppwriteException) {
                writeToFile("${e.message}:${e.code}:${e.type}")
            }

            try {
                streams.create("refused").collect { writeToFile(describe(it)) }
            } catch (e: AppwriteException) {
                writeToFile("${e.message}:${e.code}")
            }

            val endless = streams.create("endless")
            writeToFile(describe(endless.first()))
            writeToFile(streams.getClosed().result)

            // Cancelled while the collection waits for an event that never comes.
            withTimeoutOrNull(1000) {
                streams.create("quiet").collect { writeToFile(describe(it)) }
            }
            writeToFile(streams.getClosed().result)

            try {
                streams.create("dropped").collect { writeToFile(describe(it)) }
            } catch (e: IOException) {
                writeToFile("STREAM_DROPPED:passed")
            }

            try {
                client.setEndpoint("htp://cloud.appwrite.io/v1")
            } catch (e: IllegalArgumentException) {
                writeToFile(e.message)
            }

            general.empty()

            val url = general.oauth2(
                clientId = "clientId",
                scopes = listOf("test"),
                state = "123456",
                success = "https://localhost",
                failure = "https://localhost",
            )
            writeToFile(url)

            // Query helper tests
            writeToFile(Query.equal("released", listOf(true)))
            writeToFile(Query.equal("title", listOf("Spiderman", "Dr. Strange")))
            writeToFile(Query.notEqual("title", "Spiderman"))
            writeToFile(Query.notEqual("statusCode", listOf(200, 201)))
            writeToFile(Query.lessThan("releasedYear", 1990))
            writeToFile(Query.greaterThan("releasedYear", 1990))
            writeToFile(Query.search("name", "john"))
            writeToFile(Query.isNull("name"))
            writeToFile(Query.isNotNull("name"))
            writeToFile(Query.between("age", 50, 100))
            writeToFile(Query.between("age", 50.5, 100.5))
            writeToFile(Query.between("name", "Anna", "Brad"))
            writeToFile(Query.startsWith("name", "Ann"))
            writeToFile(Query.endsWith("name", "nne"))
            writeToFile(Query.select(listOf("name", "age")))
            writeToFile(Query.orderAsc("title"))
            writeToFile(Query.orderDesc("title"))
            writeToFile(Query.orderRandom())
            writeToFile(Query.cursorAfter("my_movie_id"))
            writeToFile(Query.cursorBefore("my_movie_id"))
            writeToFile(Query.limit(50))
            writeToFile(Query.offset(20))
            writeToFile(Query.contains("title", listOf("Spider")))
            writeToFile(Query.contains("labels", listOf("first")))
            writeToFile(Query.containsAny("labels", listOf("first", "second")))
            writeToFile(Query.containsAll("labels", listOf("first", "second")))

            // New query methods
            writeToFile(Query.notContains("title", listOf("Spider")))
            writeToFile(Query.notSearch("name", "john"))
            writeToFile(Query.notBetween("age", 50, 100))
            writeToFile(Query.notStartsWith("name", "Ann"))
            writeToFile(Query.notEndsWith("name", "nne"))
            writeToFile(Query.createdBefore("2023-01-01"))
            writeToFile(Query.createdAfter("2023-01-01"))
            writeToFile(Query.createdBetween("2023-01-01", "2023-12-31"))
            writeToFile(Query.updatedBefore("2023-01-01"))
            writeToFile(Query.updatedAfter("2023-01-01"))
            writeToFile(Query.updatedBetween("2023-01-01", "2023-12-31"))
            
            // Spatial Distance query tests
            writeToFile(Query.distanceEqual("location", listOf(listOf(40.7128, -74), listOf(40.7128, -74)), 1000))
            writeToFile(Query.distanceEqual("location", listOf(40.7128, -74), 1000, true))
            writeToFile(Query.distanceNotEqual("location", listOf(40.7128, -74), 1000))
            writeToFile(Query.distanceNotEqual("location", listOf(40.7128, -74), 1000, true))
            writeToFile(Query.distanceGreaterThan("location", listOf(40.7128, -74), 1000))
            writeToFile(Query.distanceGreaterThan("location", listOf(40.7128, -74), 1000, true))
            writeToFile(Query.distanceLessThan("location", listOf(40.7128, -74), 1000))
            writeToFile(Query.distanceLessThan("location", listOf(40.7128, -74), 1000, true))
            writeToFile(Query.vectorDot("embedding", listOf(0.1, 0.2, 0.3)))
            writeToFile(Query.vectorCosine("embedding", listOf(0.1, 0.2, 0.3)))
            writeToFile(Query.vectorEuclidean("embedding", listOf(0.1, 0.2, 0.3)))

            // Spatial query tests
            writeToFile(Query.intersects("location", listOf(40.7128, -74)))
            writeToFile(Query.notIntersects("location", listOf(40.7128, -74)))
            writeToFile(Query.crosses("location", listOf(40.7128, -74)))
            writeToFile(Query.notCrosses("location", listOf(40.7128, -74)))
            writeToFile(Query.overlaps("location", listOf(40.7128, -74)))
            writeToFile(Query.notOverlaps("location", listOf(40.7128, -74)))
            writeToFile(Query.touches("location", listOf(40.7128, -74)))
            writeToFile(Query.notTouches("location", listOf(40.7128, -74)))
            writeToFile(Query.contains("location", listOf(listOf(40.7128, -74), listOf(40.7128, -74))))
            writeToFile(Query.notContains("location", listOf(listOf(40.7128, -74), listOf(40.7128, -74))))
            writeToFile(Query.equal("location", listOf(listOf(40.7128, -74), listOf(40.7128, -74))))
            writeToFile(Query.notEqual("location", listOf(listOf(40.7128, -74), listOf(40.7128, -74))))
            
            writeToFile(Query.or(listOf(Query.equal("released", listOf(true)), Query.lessThan("releasedYear", 1990))))
            writeToFile(Query.and(listOf(Query.equal("released", listOf(false)), Query.greaterThan("releasedYear", 2015))))

            // regex, exists, notExists, elemMatch
            writeToFile(Query.regex("name", "pattern.*"))
            writeToFile(Query.exists(listOf("attr1", "attr2")))
            writeToFile(Query.notExists(listOf("attr1", "attr2")))
            writeToFile(Query.elemMatch("friends", listOf(
                Query.equal("name", "Alice"),
                Query.greaterThan("age", 18)
            )))
            writeToFile(Query.relationship("comments", listOf(
                Query.equal("approved", true),
                Query.limit(2)
            )))
            val queryTransport = general.listRows(
                listOf(
                    Query.count("*", "total"),
                    Query.join("orders", "\$id", "customerId"),
                    Query.groupBy(listOf("status")),
                    Query.distinct(),
                    Query.covers("location", listOf(1, 2)),
                    Query.countDistinct("year", "uniqueYears"),
                    Query.sum("price", "total"),
                    Query.avg("price", "avgPrice"),
                    Query.min("price", "lowest"),
                    Query.max("price", "highest"),
                    Query.stddev("price", "sd"),
                    Query.stddevPop("price", "sdp"),
                    Query.stddevSamp("price", "sds"),
                    Query.variance("price", "var"),
                    Query.varPop("price", "vp"),
                    Query.varSamp("price", "vs"),
                    Query.bitAnd("flags", "band"),
                    Query.bitOr("flags", "bor"),
                    Query.bitXor("flags", "bxor"),
                    Query.having(listOf(Query.greaterThan("total", 1))),
                    Query.leftJoin("orders", "\$id", "customerId", "=", "ord"),
                    Query.rightJoin("orders", "\$id", "customerId"),
                    Query.fullOuterJoin("orders", "\$id", "customerId"),
                    Query.crossJoin("orders", "ord"),
                    Query.on("\$id", "customerId"),
                    Query.leftJoin("orders", "ord", listOf(
                        Query.on("\$id", "customerId"),
                        Query.equal("ord.status", "paid"),
                    )),
                    Query.notCovers("location", listOf(1, 2)),
                    Query.spatialEquals("location", listOf(1, 2)),
                    Query.notSpatialEquals("location", listOf(1, 2)),
                ) + Query.page(2, 10) + Query.builder().limit(1).build()
            )
            writeToFile(queryTransport.result)

            // Permission & Roles helper tests
            writeToFile(Permission.read(Role.any()))
            writeToFile(Permission.write(Role.user(ID.custom("userid"))))
            writeToFile(Permission.create(Role.users()))
            writeToFile(Permission.update(Role.guests()))
            writeToFile(Permission.delete(Role.team("teamId", "owner")))
            writeToFile(Permission.delete(Role.team("teamId")))
            writeToFile(Permission.create(Role.member("memberId")))
            writeToFile(Permission.update(Role.users("verified")));
            writeToFile(Permission.update(Role.user(ID.custom("userid"), "unverified")));
            writeToFile(Permission.create(Role.label("admin")));

            // ID helper tests
            writeToFile(ID.unique())
            writeToFile(ID.custom("custom_id"))

            JavaInterop.run(general, "../../../resources/file.png").forEach { writeToFile(it) }

            // Topic helper tests
            writeToFile(Topic.path(listOf("user", "123", "notification")).toString())
            writeToFile(Topic.path(listOf("org", "42", "user", "123")).path(listOf("notification")).toString())
            val topicErrorCases = listOf(
                "empty path" to emptyList<String>(),
                "empty level" to listOf("user", ""),
                "slash" to listOf("user/123"),
                "plus" to listOf("user", "a+b"),
                "hash" to listOf("user", "#"),
                "nul" to listOf("user", "a\u0000b"),
            )
            for ((name, levels) in topicErrorCases) {
                try {
                    Topic.path(levels)
                    writeToFile("Topic $name:failed")
                } catch (e: IllegalArgumentException) {
                    writeToFile("Topic $name:passed")
                }
            }

            // Operator helper tests
            writeToFile(Operator.increment(1))
            writeToFile(Operator.increment(5, 100))
            writeToFile(Operator.decrement(1))
            writeToFile(Operator.decrement(3, 0))
            writeToFile(Operator.multiply(2))
            writeToFile(Operator.multiply(3, 1000))
            writeToFile(Operator.divide(2))
            writeToFile(Operator.divide(4, 1))
            writeToFile(Operator.modulo(5))
            writeToFile(Operator.power(2))
            writeToFile(Operator.power(3, 100))
            writeToFile(Operator.arrayAppend(listOf("item1", "item2")))
            writeToFile(Operator.arrayPrepend(listOf("first", "second")))
            writeToFile(Operator.arrayInsert(0, "newItem"))
            writeToFile(Operator.arrayRemove("oldItem"))
            writeToFile(Operator.arrayUnique())
            writeToFile(Operator.arrayIntersect(listOf("a", "b", "c")))
            writeToFile(Operator.arrayDiff(listOf("x", "y")))
            writeToFile(Operator.arrayFilter(Condition.EQUAL, "test"))
            writeToFile(Operator.stringConcat("suffix"))
            writeToFile(Operator.stringReplace("old", "new"))
            writeToFile(Operator.toggle())
            writeToFile(Operator.dateAddDays(7))
            writeToFile(Operator.dateSubDays(3))
            writeToFile(Operator.dateSetNow())

            mock = general.headers()
            writeToFile(mock.result)
        }
    }

    private fun writeToFile(string: String?) {
        val text = "${string ?: ""}\n"
        File("result.txt").appendText(text)
    }

    private fun parse(json: String): String? {
        return try {
            json.fromJson<Map<String, Any>>()["result"] as? String
        } catch (exception: Exception) {
            null
        }
    }
}

class RequestNullEncodingTest {
    @Test
    fun testClientJsonBodyPreservesNestedNullsAndOmitsOptionalParams() = runBlocking {
        val client = Client()
            .setProject("123456")
            .setSelfSigned(true)
        val request = client.prepareRequest(
            method = "PATCH",
            path = "/v1/tablesdb/db/tables/tbl/rows/row",
            headers = mapOf("content-type" to "application/json"),
            params = mapOf(
                "data" to mapOf(
                    "backgroundType" to "SOLID_COLOR",
                    "solidColorIndex" to null,
                ),
                "permissions" to null,
            )
        )

        val body = requestBodyUtf8(request.body!!)
        assertTrue(body.contains("\"solidColorIndex\":null"))
        assertTrue(body.contains("\"backgroundType\":\"SOLID_COLOR\""))
        assertFalse(body.contains("permissions"))
    }

    @Test
    fun testClientGetOmitsNullQueryParams() = runBlocking {
        val client = Client()
            .setProject("123456")
            .setSelfSigned(true)
        val request = client.prepareRequest(
            method = "GET",
            path = "/v1/mock/tests/foo",
            params = mapOf(
                "x" to "1",
                "empty" to null,
            )
        )

        val url = request.url.toString()
        assertTrue(url.contains("x=1"))
        assertFalse(url.contains("empty"))
        assertFalse(url.contains("null"))
    }

    @Test
    fun testClientMultipartOmitsNullParts() = runBlocking {
        val client = Client()
            .setProject("123456")
            .setSelfSigned(true)
        val request = client.prepareRequest(
            method = "POST",
            path = "/v1/storage/files",
            headers = mapOf("content-type" to MultipartBody.FORM.toString()),
            params = mapOf(
                "fileId" to "abc",
                "permissions" to null,
            )
        )

        val body = request.body as MultipartBody
        val dispositions = body.parts.map { part ->
            part.headers?.get("Content-Disposition").orEmpty()
        }
        assertTrue(dispositions.any { it.contains("fileId") })
        assertFalse(dispositions.any { it.contains("permissions") })
        assertFalse(requestBodyUtf8(body).contains("null"))
    }

    private fun requestBodyUtf8(body: okhttp3.RequestBody): String {
        val buffer = Buffer()
        body.writeTo(buffer)
        return buffer.readUtf8()
    }
}
