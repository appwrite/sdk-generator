using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Net;
using System.Net.Http;
using System.Threading;
using System.Text.Json;
using System.Threading.Tasks;

using Appwrite;
using Appwrite.Models;
using Appwrite.Enums;
using Appwrite.Services;
using NUnit.Framework;
// Appwrite.Models also has a Topic (the messaging model); the push topic builder is meant here.
using Topic = Appwrite.Topic;

namespace AppwriteTests
{
    public class Tests
    {
        [SetUp]
        public void Setup()
        {
            TestContext.WriteLine("Test Started");
        }

        [Test]
        public async Task Test1()
        {
            var client = new Client()
                .AddHeader("Origin", "http://localhost")
                .SetProject("console")
                .SetSelfSigned(true);
            var sdkHeaders = client.GetHeaders();
            TestContext.WriteLine($"x-sdk-name: {sdkHeaders["x-sdk-name"]}; x-sdk-platform: {sdkHeaders["x-sdk-platform"]}; x-sdk-language: {sdkHeaders["x-sdk-language"]}; x-sdk-version: {sdkHeaders["x-sdk-version"]}");

            var foo = new Foo(client);
            var bar = new Bar(client);
            var general = new General(client);

            Mock mock;
            // Foo Tests
            mock = await foo.Get("string", 123, new List<string>() { "string in array" });
            TestContext.WriteLine(mock.Result);

            mock = await foo.Post("string", 123, new List<string>() { "string in array" });
            TestContext.WriteLine(mock.Result);

            mock = await foo.Put("string", 123, new List<string>() { "string in array" });
            TestContext.WriteLine(mock.Result);

            mock = await foo.Patch("string", 123, new List<string>() { "string in array" });
            TestContext.WriteLine(mock.Result);

            mock = await foo.Delete("string", 123, new List<string>() { "string in array" });
            TestContext.WriteLine(mock.Result);

            // Bar Tests
            mock = await bar.Get("string", 123, new List<string>() { "string in array" });
            TestContext.WriteLine(mock.Result);

            mock = await bar.Post("string", 123, new List<string>() { "string in array" });
            TestContext.WriteLine(mock.Result);

            mock = await bar.Put("string", 123, new List<string>() { "string in array" });
            TestContext.WriteLine(mock.Result);

            mock = await bar.Patch("string", 123, new List<string>() { "string in array" });
            TestContext.WriteLine(mock.Result);

            mock = await bar.Delete("string", 123, new List<string>() { "string in array" });
            TestContext.WriteLine(mock.Result);

            // General Tests
            // A redirect is reported as an error, not followed with the API key.
            try
            {
                await general.Redirect();
                throw new System.Exception("A redirect was followed");
            }
            catch (AppwriteException e)
            {
                TestContext.WriteLine($"{e.Code}:{e.Message}");
            }

            // The client keeps no cookies, so the one set-cookie sets is not sent back.
            TestContext.WriteLine((await general.SetCookie()).Result);
            try
            {
                await general.GetCookie();
                throw new System.Exception("A cookie from an earlier response was sent");
            }
            catch (AppwriteException e)
            {
                TestContext.WriteLine(e.Message);
            }

            foreach (var ids in new[] { new[] { "", "0" }, new[] { "0", "" } })
            {
                try
                {
                    await general.ValidatePath(ids[1], ids[0]);
                    throw new System.Exception("Empty path parameter was accepted");
                }
                catch (AppwriteException e)
                {
                    TestContext.WriteLine(e.Message);
                }
            }
            TestContext.WriteLine((await general.ValidatePath("0", "0")).Result);
            // The mock routes are registered at the encoded paths, so each call only reaches
            // its route if the ID is escaped as one segment.
            TestContext.WriteLine((await general.GetPath("grant/special&id")).Result);
            TestContext.WriteLine((await general.GetPath("../grant?special=id#x y%")).Result);
            TestContext.WriteLine((await general.GetPath("unique()")).Result);
            foreach (var id in new[] { ".", ".." })
            {
                try
                {
                    await general.GetPath(id);
                    throw new System.Exception("Dot path segment was accepted");
                }
                catch (AppwriteException e)
                {
                    TestContext.WriteLine(e.Message);
                }
            }
            TestContext.WriteLine((await general.GetQuery("a&b+c#d=e%f", new List<string>() { "a&b", "c+d#e" })).Result);

            string zone = await new Plaintext(client).GetZone();
            TestContext.WriteLine(zone);
            TestContext.WriteLine((await general.GetMixed()).Result);
            var imported = await new Plaintext(client).ImportZone("www 3600 IN A 192.0.2.1");
            TestContext.WriteLine(imported);
            imported = await new Plaintext(client).ImportZone("www 3600 IN A 192.0.2.1", InputFile.FromPath("../../../../../../resources/file.png"));
            TestContext.WriteLine(imported);

            var union = (UnionMock)await general.GetUnion("shared");
            TestContext.WriteLine(union.Result);

            mock = await general.OptionalUpload("conversation without a required file");
            TestContext.WriteLine(mock.Result);
            mock = await general.OptionalUpload("conversation without a required file", InputFile.FromPath("../../../../../../resources/file.png"));
            TestContext.WriteLine(mock.Result);
            mock = await general.OptionalUpload("conversation without a required file", metadata: new Dictionary<string, object> { { "source", "sdk" }, { "uri", "café" } });
            TestContext.WriteLine(mock.Result);
            mock = await general.OptionalUpload("conversation without a required file", InputFile.FromPath("../../../../../../resources/file.png"), new Dictionary<string, object> { { "source", "sdk" }, { "uri", "café" } });
            TestContext.WriteLine(mock.Result);

            mock = await general.Upload("string", 123, new List<string>() { "string in array" }, InputFile.FromPath("../../../../../../resources/file.png"));
            TestContext.WriteLine(mock.Result);

            mock = await general.Upload("string", 123, new List<string>() { "string in array" }, InputFile.FromPath("../../../../../../resources/large_file.mp4"));
            TestContext.WriteLine(mock.Result);

            var info = new FileInfo("../../../../../../resources/file.png");
            mock = await general.Upload("string", 123, new List<string>() { "string in array" }, InputFile.FromStream(info.OpenRead(), "file.png", "image/png"));
            TestContext.WriteLine(mock.Result);

            info = new FileInfo("../../../../../../resources/large_file.mp4");
            mock = await general.Upload("string", 123, new List<string>() { "string in array" }, InputFile.FromStream(info.OpenRead(), "large_file.mp4", "video/mp4"));
            TestContext.WriteLine(mock.Result);

            mock = await general.Upload("string", 123, new List<string>() { "string in array" }, InputFile.FromBytes(new byte[5 * 1024 * 1024], "boundary.bin", "application/octet-stream"));
            TestContext.WriteLine(mock.Result);

            var profile = await general.UploadGeneric(InputFile.FromPath("../../../../../../resources/file.png"));
            TestContext.WriteLine(profile.Prefs.Data["result"]);

            TestContext.WriteLine(System.Text.Encoding.UTF8.GetString(await general.Download()));

            mock = await general.Enum(MockType.First);
            TestContext.WriteLine(mock.Result);

            // Request model tests
            mock = await general.CreatePlayer(new Player("player1", "John Doe", 100));
            TestContext.WriteLine(mock.Result);

            mock = await general.CreatePlayers(new List<Player> {
                new Player("player1", "John Doe", 100),
                new Player("player2", "Jane Doe", 200)
            });
            TestContext.WriteLine(mock.Result);

            var preset = await general.GetPreset();
            TestContext.WriteLine($"preset: name={preset.Name}, count={preset.Count}, enabled={preset.Enabled.ToString().ToLowerInvariant()}");
            foreach (var item in (await general.ListPresets()).Presets)
            {
                TestContext.WriteLine($"preset: name={item.Name}, count={item.Count}, enabled={item.Enabled.ToString().ToLowerInvariant()}");
            }
            TestContext.WriteLine($"empty presets: {(await general.ListEmptyPresets()).Presets.Count}");
            TestContext.WriteLine($"preset verified: {preset.Verified?.ToString() ?? "null"}");
            TestContext.WriteLine($"preset scopes: {string.Join(",", (preset.Scopes ?? new List<PresetScopes>()).ConvertAll(scope => scope.Value))}");

            try
            {
                await general.Error400();
            }
            catch (AppwriteException e)
            {
                TestContext.WriteLine(e.Message);
                TestContext.WriteLine(e.Response);
            }

            try
            {
                await general.Error500();
            }
            catch (AppwriteException e)
            {
                TestContext.WriteLine(e.Message);
                TestContext.WriteLine(e.Response);
            }

            try
            {
                await general.Error502();
            }
            catch (AppwriteException e)
            {
                TestContext.WriteLine(e.Message);
                TestContext.WriteLine(e.Response);
            }

            // Streams
            var streams = new Streams(client);
            // The first stream pauses for longer than this timeout, which covers
            // the wait for a response and not the events that follow.
            var patient = new Streams(new Client(http: new HttpClient() { Timeout = TimeSpan.FromSeconds(1) })
                .AddHeader("Origin", "http://localhost")
                .SetProject("console"));

            static string Describe(StreamEvent streamEvent) => streamEvent.Name == "result"
                ? Mock.From(map: streamEvent.Data).Result
                : $"{streamEvent.Name}:{(streamEvent.Data.TryGetValue("label", out var label) ? label : streamEvent.Data["data"])}";

            await foreach (var streamEvent in patient.Create("events"))
            {
                TestContext.WriteLine(Describe(streamEvent));
            }

            try
            {
                await foreach (var streamEvent in streams.Create("error"))
                {
                    TestContext.WriteLine(Describe(streamEvent));
                }
            }
            catch (AppwriteException e)
            {
                TestContext.WriteLine($"{e.Message}:{e.Code}:{e.Type}");
            }

            try
            {
                await foreach (var streamEvent in streams.Create("refused"))
                {
                    TestContext.WriteLine(Describe(streamEvent));
                }
            }
            catch (AppwriteException e)
            {
                TestContext.WriteLine($"{e.Message}:{e.Code}");
            }

            var endless = streams.Create("endless");
            await foreach (var streamEvent in endless)
            {
                TestContext.WriteLine(Describe(streamEvent));
                break;
            }
            // Disposing the response alone would keep the connection for two more seconds.
            var closing = System.Diagnostics.Stopwatch.StartNew();
            TestContext.WriteLine((await streams.GetClosed()).Result);
            Assert.That(closing.ElapsedMilliseconds, Is.LessThan(1500), "The connection was closed late");

            // Cancelled while the loop waits for an event that never comes.
            using var cancellation = new CancellationTokenSource(TimeSpan.FromSeconds(1));
            try
            {
                await foreach (var streamEvent in streams.Create("quiet", cancellation.Token))
                {
                    TestContext.WriteLine(Describe(streamEvent));
                }
            }
            catch (OperationCanceledException)
            {
            }
            TestContext.WriteLine((await streams.GetClosed()).Result);

            try
            {
                await foreach (var streamEvent in streams.Create("dropped"))
                {
                    TestContext.WriteLine(Describe(streamEvent));
                }
            }
            catch (Exception)
            {
                TestContext.WriteLine("STREAM_DROPPED:passed");
            }

            try
            {
                client.SetEndpoint("htp://cloud.appwrite.io/v1");
            }
            catch (AppwriteException e)
            {
                TestContext.WriteLine(e.Message);
            }

            await general.Empty();

            var url = await general.Oauth2(
                clientId: "clientId",
                scopes: new List<string>() {"test"},
                state: "123456",
                success: "https://localhost",
                failure: "https://localhost"
            );
            TestContext.WriteLine(url);

            // Query helper tests
            TestContext.WriteLine(Query.Equal("released", new List<bool> { true }));
            TestContext.WriteLine(Query.Equal("title", new List<string> { "Spiderman", "Dr. Strange" }));
            TestContext.WriteLine(Query.NotEqual("title", "Spiderman"));
            TestContext.WriteLine(Query.NotEqual("statusCode", new List<int> { 200, 201 }));
            TestContext.WriteLine(Query.LessThan("releasedYear", 1990));
            TestContext.WriteLine(Query.GreaterThan("releasedYear", 1990));
            TestContext.WriteLine(Query.Search("name", "john"));
            TestContext.WriteLine(Query.IsNull("name"));
            TestContext.WriteLine(Query.IsNotNull("name"));
            TestContext.WriteLine(Query.Between("age", 50, 100));
            TestContext.WriteLine(Query.Between("age", 50.5, 100.5));
            TestContext.WriteLine(Query.Between("name", "Anna", "Brad"));
            TestContext.WriteLine(Query.StartsWith("name", "Ann"));
            TestContext.WriteLine(Query.EndsWith("name", "nne"));
            TestContext.WriteLine(Query.Select(new List<string> { "name", "age" }));
            TestContext.WriteLine(Query.OrderAsc("title"));
            TestContext.WriteLine(Query.OrderDesc("title"));
            TestContext.WriteLine(Query.OrderRandom());
            TestContext.WriteLine(Query.CursorAfter("my_movie_id"));
            TestContext.WriteLine(Query.CursorBefore("my_movie_id"));
            TestContext.WriteLine(Query.Limit(50));
            TestContext.WriteLine(Query.Offset(20));
            TestContext.WriteLine(Query.Contains("title", "Spider"));
            TestContext.WriteLine(Query.Contains("labels", "first"));
            TestContext.WriteLine(Query.ContainsAny("labels", new List<string> { "first", "second" }));
            TestContext.WriteLine(Query.ContainsAll("labels", new List<string> { "first", "second" }));

            // New query methods
            TestContext.WriteLine(Query.NotContains("title", "Spider"));
            TestContext.WriteLine(Query.NotSearch("name", "john"));
            TestContext.WriteLine(Query.NotBetween("age", 50, 100));
            TestContext.WriteLine(Query.NotStartsWith("name", "Ann"));
            TestContext.WriteLine(Query.NotEndsWith("name", "nne"));
            TestContext.WriteLine(Query.CreatedBefore("2023-01-01"));
            TestContext.WriteLine(Query.CreatedAfter("2023-01-01"));
            TestContext.WriteLine(Query.CreatedBetween("2023-01-01", "2023-12-31"));
            TestContext.WriteLine(Query.UpdatedBefore("2023-01-01"));
            TestContext.WriteLine(Query.UpdatedAfter("2023-01-01"));
            TestContext.WriteLine(Query.UpdatedBetween("2023-01-01", "2023-12-31"));
            
            // Spatial Distance query tests
            TestContext.WriteLine(Query.DistanceEqual("location", new List<object> { new List<object> { 40.7128, -74 }, new List<object> { 40.7128, -74 } }, 1000));
            TestContext.WriteLine(Query.DistanceEqual("location", new List<object> { 40.7128, -74 }, 1000, true));
            TestContext.WriteLine(Query.DistanceNotEqual("location", new List<object> { 40.7128, -74 }, 1000));
            TestContext.WriteLine(Query.DistanceNotEqual("location", new List<object> { 40.7128, -74 }, 1000, true));
            TestContext.WriteLine(Query.DistanceGreaterThan("location", new List<object> { 40.7128, -74 }, 1000));
            TestContext.WriteLine(Query.DistanceGreaterThan("location", new List<object> { 40.7128, -74 }, 1000, true));
            TestContext.WriteLine(Query.DistanceLessThan("location", new List<object> { 40.7128, -74 }, 1000));
            TestContext.WriteLine(Query.DistanceLessThan("location", new List<object> { 40.7128, -74 }, 1000, true));
            TestContext.WriteLine(Query.VectorDot("embedding", new List<double> { 0.1, 0.2, 0.3 }));
            TestContext.WriteLine(Query.VectorCosine("embedding", new List<double> { 0.1, 0.2, 0.3 }));
            TestContext.WriteLine(Query.VectorEuclidean("embedding", new List<double> { 0.1, 0.2, 0.3 }));
            
            // Spatial query tests
            TestContext.WriteLine(Query.Intersects("location", new List<object> { 40.7128, -74 }));
            TestContext.WriteLine(Query.NotIntersects("location", new List<object> { 40.7128, -74 }));
            TestContext.WriteLine(Query.Crosses("location", new List<object> { 40.7128, -74 }));
            TestContext.WriteLine(Query.NotCrosses("location", new List<object> { 40.7128, -74 }));
            TestContext.WriteLine(Query.Overlaps("location", new List<object> { 40.7128, -74 }));
            TestContext.WriteLine(Query.NotOverlaps("location", new List<object> { 40.7128, -74 }));
            TestContext.WriteLine(Query.Touches("location", new List<object> { 40.7128, -74 }));
            TestContext.WriteLine(Query.NotTouches("location", new List<object> { 40.7128, -74 }));
            TestContext.WriteLine(Query.Contains("location", new List<object> { new List<object> { 40.7128, -74 }, new List<object> { 40.7128, -74 } }));
            TestContext.WriteLine(Query.NotContains("location", new List<object> { new List<object> { 40.7128, -74 }, new List<object> { 40.7128, -74 } }));
            TestContext.WriteLine(Query.Equal("location", new List<object> { new List<object> { 40.7128, -74 }, new List<object> { 40.7128, -74 } }));
            TestContext.WriteLine(Query.NotEqual("location", new List<object> { new List<object> { 40.7128, -74 }, new List<object> { 40.7128, -74 } }));
            
            TestContext.WriteLine(Query.Or(
                new List<string> {
                    Query.Equal("released", true),
                    Query.LessThan("releasedYear", 1990)
                }
            ));
            TestContext.WriteLine(Query.And(
                new List<string> {
                    Query.Equal("released", false),
                    Query.GreaterThan("releasedYear", 2015)
                }
            ));

            // regex, exists, notExists, elemMatch
            TestContext.WriteLine(Query.Regex("name", "pattern.*"));
            TestContext.WriteLine(Query.Exists(new List<string> { "attr1", "attr2" }));
            TestContext.WriteLine(Query.NotExists(new List<string> { "attr1", "attr2" }));
            TestContext.WriteLine(Query.ElemMatch("friends", new List<string> {
                Query.Equal("name", "Alice"),
                Query.GreaterThan("age", 18)
            }));
            TestContext.WriteLine(Query.Relationship("comments", new List<string> {
                Query.Equal("approved", true),
                Query.Limit(2)
            }));
            var transportQueries = new List<string>
            {
                Query.Count("*", "total"),
                Query.Join("orders", "$id", "customerId"),
                Query.GroupBy(new List<string> { "status" }),
                Query.Distinct(),
                Query.Covers("location", new List<object> { 1, 2 }),
                Query.CountDistinct("year", "uniqueYears"),
                Query.Sum("price", "total"),
                Query.Avg("price", "avgPrice"),
                Query.Min("price", "lowest"),
                Query.Max("price", "highest"),
                Query.Stddev("price", "sd"),
                Query.StddevPop("price", "sdp"),
                Query.StddevSamp("price", "sds"),
                Query.Variance("price", "var"),
                Query.VarPop("price", "vp"),
                Query.VarSamp("price", "vs"),
                Query.BitAnd("flags", "band"),
                Query.BitOr("flags", "bor"),
                Query.BitXor("flags", "bxor"),
                Query.Having(new List<string> { Query.GreaterThan("total", 1) }),
                Query.LeftJoin("orders", "$id", "customerId", "=", "ord"),
                Query.RightJoin("orders", "$id", "customerId"),
                Query.FullOuterJoin("orders", "$id", "customerId"),
                Query.CrossJoin("orders", "ord"),
                Query.On("$id", "customerId"),
                Query.LeftJoin("orders", "ord", new List<string> {
                    Query.On("$id", "customerId"),
                    Query.Equal("ord.status", "paid"),
                }),
                Query.NotCovers("location", new List<object> { 1, 2 }),
                Query.SpatialEquals("location", new List<object> { 1, 2 }),
                Query.NotSpatialEquals("location", new List<object> { 1, 2 }),
            };
            transportQueries.AddRange(Query.Page(2, 10));
            transportQueries.AddRange(new Query.Builder().Limit(1).Build());
            var queryTransport = await general.ListRows(transportQueries);
            TestContext.WriteLine(queryTransport.Result);

            // Permission & Roles helper tests
            TestContext.WriteLine(Permission.Read(Role.Any()));
            TestContext.WriteLine(Permission.Write(Role.User(ID.Custom("userid"))));
            TestContext.WriteLine(Permission.Create(Role.Users()));
            TestContext.WriteLine(Permission.Update(Role.Guests()));
            TestContext.WriteLine(Permission.Delete(Role.Team("teamId", "owner")));
            TestContext.WriteLine(Permission.Delete(Role.Team("teamId")));
            TestContext.WriteLine(Permission.Create(Role.Member("memberId")));
            TestContext.WriteLine(Permission.Update(Role.Users("verified")));
            TestContext.WriteLine(Permission.Update(Role.User(ID.Custom("userid"), "unverified")));
            TestContext.WriteLine(Permission.Create(Role.Label("admin")));

            // ID helper tests
            TestContext.WriteLine(ID.Unique());
            TestContext.WriteLine(ID.Custom("custom_id"));

            // Topic helper tests
            TestContext.WriteLine(Topic.Path(new[] { "user", "123", "notification" }).ToString());
            TestContext.WriteLine(Topic.Path(new[] { "org", "42", "user", "123" }).Path(new[] { "notification" }).ToString());
            var topicCases = new (string Name, string[] Levels)[]
            {
                ("empty path", new string[0]),
                ("empty level", new[] { "user", "" }),
                ("slash", new[] { "user/123" }),
                ("plus", new[] { "user", "a+b" }),
                ("hash", new[] { "user", "#" }),
                ("nul", new[] { "user", "a\0b" }),
            };
            foreach (var (name, levels) in topicCases)
            {
                try
                {
                    Topic.Path(levels);
                    TestContext.WriteLine($"Topic {name}:failed");
                }
                catch (System.ArgumentException)
                {
                    TestContext.WriteLine($"Topic {name}:passed");
                }
            }
            try
            {
                Query.Page(50000000, 50);
                TestContext.WriteLine("Query page overflow:failed");
            }
            catch (System.OverflowException)
            {
                TestContext.WriteLine("Query page overflow:passed");
            }

            // Operator helper tests
            TestContext.WriteLine(Operator.Increment(1));
            TestContext.WriteLine(Operator.Increment(5, 100));
            TestContext.WriteLine(Operator.Decrement(1));
            TestContext.WriteLine(Operator.Decrement(3, 0));
            TestContext.WriteLine(Operator.Multiply(2));
            TestContext.WriteLine(Operator.Multiply(3, 1000));
            TestContext.WriteLine(Operator.Divide(2));
            TestContext.WriteLine(Operator.Divide(4, 1));
            TestContext.WriteLine(Operator.Modulo(5));
            TestContext.WriteLine(Operator.Power(2));
            TestContext.WriteLine(Operator.Power(3, 100));
            TestContext.WriteLine(Operator.ArrayAppend(new List<object> { "item1", "item2" }));
            TestContext.WriteLine(Operator.ArrayPrepend(new List<object> { "first", "second" }));
            TestContext.WriteLine(Operator.ArrayInsert(0, "newItem"));
            TestContext.WriteLine(Operator.ArrayRemove("oldItem"));
            TestContext.WriteLine(Operator.ArrayUnique());
            TestContext.WriteLine(Operator.ArrayIntersect(new List<object> { "a", "b", "c" }));
            TestContext.WriteLine(Operator.ArrayDiff(new List<object> { "x", "y" }));
            TestContext.WriteLine(Operator.ArrayFilter(Condition.Equal, "test"));
            TestContext.WriteLine(Operator.StringConcat("suffix"));
            TestContext.WriteLine(Operator.StringReplace("old", "new"));
            TestContext.WriteLine(Operator.Toggle());
            TestContext.WriteLine(Operator.DateAddDays(7));
            TestContext.WriteLine(Operator.DateSubDays(3));
            TestContext.WriteLine(Operator.DateSetNow());

            mock = await general.Headers();
            TestContext.WriteLine(mock.Result);

            var culture = CultureInfo.CurrentCulture;
            CultureInfo.CurrentCulture = new CultureInfo("de-DE");
            var row = JsonSerializer.Deserialize<Dictionary<string, object>>(
                "{\"result\":\"2026-10-16T22:10:08.123+00:00\",\"$createdAt\":\"2026-10-16T22:10:08.123+00:00\"}",
                Client.DeserializerOptions)!;
            TestContext.WriteLine($"datetime property: {Mock.From(row).Result}");
            TestContext.WriteLine($"datetime data: {Preferences.From(row).Data["$createdAt"]}");
            CultureInfo.CurrentCulture = culture;

            await TestGzipResponse(new Client());
            await TestGzipResponse(new Client(selfSigned: true));

            TestContext.WriteLine("Test Ended");
        }

        // Answers in gzip whatever the client asks for, so an SDK that does not decode fails.
        private static async Task TestGzipResponse(Client client)
        {
            const string url = "http://127.0.0.1:8099/";
            using var listener = new HttpListener();
            listener.Prefixes.Add(url);
            listener.Start();

            var call = client.SetEndpoint(url.TrimEnd('/')).Call(
                "GET", "/", new Dictionary<string, string>(), new Dictionary<string, object?>());

            var context = await listener.GetContextAsync();
            var accepted = context.Request.Headers["Accept-Encoding"];
            context.Response.ContentType = "application/json";
            context.Response.AddHeader("Content-Encoding", "gzip");
            using (var gzip = new GZipStream(context.Response.OutputStream, CompressionMode.Compress))
            {
                gzip.Write(System.Text.Encoding.UTF8.GetBytes("{\"name\":\"compressed\"}"));
            }

            var body = await call;
            var passed = accepted == "gzip" && body["name"]?.ToString() == "compressed";
            TestContext.WriteLine($"Gzip response:{(passed ? "passed" : "failed")}");
        }
    }
}
