package main

import (
	"encoding/json"
	"errors"
	"fmt"
	"path"
	"strconv"
	"strings"
	"time"

	"github.com/repoowner/reponame/v2/appwrite"
	"github.com/repoowner/reponame/v2/client"
	"github.com/repoowner/reponame/v2/file"
	"github.com/repoowner/reponame/v2/id"
	"github.com/repoowner/reponame/v2/models"
	"github.com/repoowner/reponame/v2/operator"
	"github.com/repoowner/reponame/v2/permission"
	"github.com/repoowner/reponame/v2/query"
	"github.com/repoowner/reponame/v2/role"
	"github.com/repoowner/reponame/v2/topic"
)

func main() {
	stringInArray := []string{"string in array"}

	client := appwrite.NewClient(
		appwrite.WithTimeout(60 * time.Second),
		appwrite.WithProject("console"),
	)
	client.AddHeader("Origin", "http://localhost")
	sdkHeaders := client.GetHeaders()
	fmt.Print("\n\nTest Started\n")
	fmt.Printf(
		"x-sdk-name: %s; x-sdk-platform: %s; x-sdk-language: %s; x-sdk-version: %s\n",
		sdkHeaders["x-sdk-name"],
		sdkHeaders["x-sdk-platform"],
		sdkHeaders["x-sdk-language"],
		sdkHeaders["x-sdk-version"],
	)
	testFooService(client, stringInArray)
	testBarService(client, stringInArray)
	testGeneralService(client, stringInArray)
}

func testFooService(client client.Client, stringInArray []string) {
	foo := appwrite.NewFoo(client)
	// Foo Service
	response, err := foo.Get("string", 123, stringInArray)
	if err != nil {
		fmt.Printf("foo.Get => error %v", err)
	}
	fmt.Printf("%s\n", response.Result)

	response, err = foo.Post("string", 123, stringInArray)
	if err != nil {
		fmt.Printf("foo.Post => error %v", err)
	}
	fmt.Printf("%s\n", response.Result)

	response, err = foo.Put("string", 123, stringInArray)
	if err != nil {
		fmt.Printf("foo.Put => error %v", err)
	}
	fmt.Printf("%s\n", response.Result)

	response, err = foo.Patch("string", 123, stringInArray)
	if err != nil {
		fmt.Printf("foo.Patch => error %v", err)
	}
	fmt.Printf("%s\n", response.Result)

	response, err = foo.Delete("string", 123, stringInArray)
	if err != nil {
		fmt.Printf("foo.Delete => error %v", err)
	}
	fmt.Printf("%s\n", response.Result)
}

func testBarService(client client.Client, stringInArray []string) {
	bar := appwrite.NewBar(client)
	// Bar Service
	response, err := bar.Get("string", 123, stringInArray)
	if err != nil {
		fmt.Printf("bar.Get => error %v", err)
	}
	fmt.Printf("%s\n", response.Result)

	response, err = bar.Post("string", 123, stringInArray)
	if err != nil {
		fmt.Printf("bar.Post => error %v", err)
	}
	fmt.Printf("%s\n", response.Result)

	response, err = bar.Put("string", 123, stringInArray)
	if err != nil {
		fmt.Printf("bar.Put => error %v", err)
	}
	fmt.Printf("%s\n", response.Result)

	response, err = bar.Patch("string", 123, stringInArray)
	if err != nil {
		fmt.Printf("bar.Patch => error %v", err)
	}
	fmt.Printf("%s\n", response.Result)

	response, err = bar.Delete("string", 123, stringInArray)
	if err != nil {
		fmt.Printf("bar.Delete => error %v", err)
	}
	fmt.Printf("%s\n", response.Result)
}

func testGeneralService(client client.Client, stringInArray []string) {
	general := appwrite.NewGeneral(client)
	// General Service
	// A redirect is reported as an error, not followed with the API key.
	_, err := general.Redirect()
	redirect, ok := err.(interface {
		GetStatusCode() int
		GetMessage() string
	})
	if !ok {
		panic(fmt.Sprintf("general.Redirect was followed or failed otherwise: %v", err))
	}
	fmt.Printf("%d:%s\n", redirect.GetStatusCode(), redirect.GetMessage())

	// The client keeps no cookies, so the one set-cookie sets is not sent back.
	setCookie, err := general.SetCookie()
	if err != nil {
		panic(err)
	}
	fmt.Println(setCookie.Result)
	if _, err := general.GetCookie(); err != nil {
		fmt.Println(err)
	} else {
		panic("A cookie from an earlier response was sent")
	}

	for _, ids := range [][2]string{{"", "0"}, {"0", ""}} {
		if _, err := general.ValidatePath(ids[1], ids[0]); err != nil {
			fmt.Println(err)
		} else {
			panic("Empty path parameter was accepted")
		}
	}
	validated, err := general.ValidatePath("0", "0")
	if err != nil {
		panic(err)
	}
	fmt.Println(validated.Result)

	// The mock route is registered at the ENCODED path, so this only reaches it
	// if the id is escaped on the way into the URL.
	pathResponse, err := general.GetPath("grant/special&id")
	if err != nil {
		fmt.Printf("general.GetPath => error %v", err)
	}
	fmt.Printf("%s\n", pathResponse.Result)
	for _, id := range []string{"../grant?special=id#x y%", "unique()"} {
		pathResponse, err = general.GetPath(id)
		if err != nil {
			panic(err)
		}
		fmt.Println(pathResponse.Result)
	}
	for _, id := range []string{".", ".."} {
		if _, err := general.GetPath(id); err != nil {
			fmt.Println(err)
		} else {
			panic("Dot path segment was accepted")
		}
	}

	zone, err := appwrite.NewPlaintext(client).GetZone()
	if err != nil {
		panic(err)
	}
	var text string = *zone
	fmt.Println(text)
	mixed, err := general.GetMixed()
	if err != nil {
		panic(err)
	}
	fmt.Println(mixed.Result)
	plaintext := appwrite.NewPlaintext(client)
	imported, err := plaintext.ImportZone("www 3600 IN A 192.0.2.1")
	if err != nil {
		panic(err)
	}
	fmt.Println(*imported)
	zoneFile := file.NewInputFile(path.Join("/app", "tests/resources/file.png"), "file.png")
	imported, err = plaintext.ImportZone("www 3600 IN A 192.0.2.1", plaintext.WithImportZoneZone(zoneFile))
	if err != nil {
		panic(err)
	}
	fmt.Println(*imported)

	union, err := general.GetUnion(general.WithGetUnionType("shared"))
	if err != nil {
		panic(fmt.Sprintf("general.GetUnion failed: %v", err))
	}
	fmt.Println(union.(*models.UnionMock).Result)

	message := "conversation without a required file"
	optional, err := general.OptionalUpload(message)
	if err != nil {
		panic(err)
	}
	fmt.Println(optional.Result)
	attachment := file.NewInputFile(path.Join("/app", "tests/resources/file.png"), "file.png")
	optional, err = general.OptionalUpload(message, general.WithOptionalUploadAttachment(attachment))
	if err != nil {
		panic(err)
	}
	fmt.Println(optional.Result)
	metadata := map[string]interface{}{"source": "sdk", "uri": "café"}
	optional, err = general.OptionalUpload(message, general.WithOptionalUploadMetadata(metadata))
	if err != nil {
		panic(err)
	}
	fmt.Println(optional.Result)
	optional, err = general.OptionalUpload(message, general.WithOptionalUploadAttachment(attachment), general.WithOptionalUploadMetadata(metadata))
	if err != nil {
		panic(err)
	}
	fmt.Println(optional.Result)

	testGeneralUpload(client, stringInArray)
	testGeneralUpload(client, stringInArray)
	testLargeUpload(client, stringInArray)
	testLargeUpload(client, stringInArray)
	testGenericUpload(client)

	// Extended General Responses
	testGeneralDownload(client)

	preset, err := general.GetPreset()
	if err != nil {
		fmt.Printf("general.GetPreset => error %v\n", err)
	} else {
		fmt.Printf("preset: name=%s, count=%d, enabled=%t\n", preset.Name, preset.Count, preset.Enabled)
	}

	presets, err := general.ListPresets()
	if err != nil {
		fmt.Printf("general.ListPresets => error %v\n", err)
	} else {
		for _, item := range presets.Presets {
			fmt.Printf("preset: name=%s, count=%d, enabled=%t\n", item.Name, item.Count, item.Enabled)
		}
	}
	emptyPresets, err := general.ListEmptyPresets()
	if err != nil {
		fmt.Printf("general.ListEmptyPresets => error %v\n", err)
	} else {
		fmt.Printf("empty presets: %d\n", len(emptyPresets.Presets))
	}
	if preset != nil {
		verified := "null"
		if preset.Verified != nil {
			verified = strconv.FormatBool(*preset.Verified)
		}
		fmt.Printf("preset verified: %s\n", verified)
		fmt.Printf("preset scopes: %s\n", strings.Join(preset.Scopes, ","))
	}

	// Exception Responses
	_, err = general.Error400()
	if err != nil {
		fmt.Printf("%s\n", err.Error())
		printResponse(err)
	}

	_, err = general.Error500()
	if err != nil {
		fmt.Printf("%s\n", err.Error())
		printResponse(err)
	}

	_, err = general.Error502()
	if err != nil {
		fmt.Printf("%s\n", err.Error())
		printResponse(err)
	}

	testStreams(client)

	general.Empty()

	// Test Queries
	testQueries(client)

	// Test Permission Helpers
	testPermissionHelpers()

	// Test Id Helpers
	testIdHelpers()
	testTopicHelpers()

	// Test Operator Helpers
	testOperatorHelpers()

	// Final test
	headersResponse, err := general.Headers()
	if err != nil {
		fmt.Printf("general.Headers => error %v", err)
	}
	fmt.Printf("%s\n", headersResponse.Result)
}

func testStreams(clt client.Client) {
	streams := appwrite.NewStreams(clt)

	// The request timeout is shorter than the pause in the middle of this stream.
	patient := appwrite.NewClient(
		appwrite.WithTimeout(1*time.Second),
		appwrite.WithProject("console"),
	)
	printStream(appwrite.NewStreams(patient).Create("events"))
	printStream(streams.Create("error"))
	printStream(streams.Create("refused"))

	stream, err := streams.Create("endless")
	if err != nil {
		fmt.Printf("streams.Create => error %v", err)
		return
	}
	if stream.Next() {
		fmt.Println(describeEvent(stream.Event()))
	}
	stream.Close()

	closed, err := streams.GetClosed()
	if err != nil {
		fmt.Printf("streams.GetClosed => error %v", err)
		return
	}
	fmt.Printf("%s\n", closed.Result)

	// Closed from another goroutine, while Next waits for an event that never comes.
	stream, err = streams.Create("quiet")
	if err != nil {
		fmt.Printf("streams.Create => error %v", err)
		return
	}
	time.AfterFunc(time.Second, func() { stream.Close() })
	for stream.Next() {
		fmt.Println(describeEvent(stream.Event()))
	}
	if stream.Err() != nil {
		fmt.Printf("stream.Err => error %v", stream.Err())
		return
	}
	closed, err = streams.GetClosed()
	if err != nil {
		fmt.Printf("streams.GetClosed => error %v", err)
		return
	}
	fmt.Printf("%s\n", closed.Result)

	stream, err = streams.Create("dropped")
	if err != nil {
		fmt.Printf("streams.Create => error %v", err)
		return
	}
	defer stream.Close()
	for stream.Next() {
		fmt.Println(describeEvent(stream.Event()))
	}
	if stream.Err() != nil {
		fmt.Println("STREAM_DROPPED:passed")
	}
}

func printStream(stream *client.Stream, err error) {
	if err == nil {
		defer stream.Close()
		for stream.Next() {
			fmt.Println(describeEvent(stream.Event()))
		}
		err = stream.Err()
	}

	var failure *client.AppwriteError
	if !errors.As(err, &failure) {
		return
	}
	line := fmt.Sprintf("%s:%d", failure.GetMessage(), failure.GetStatusCode())
	var response struct {
		Type string `json:"type"`
	}
	if json.Unmarshal([]byte(failure.GetResponse()), &response) == nil && response.Type != "" {
		line += ":" + response.Type
	}
	fmt.Println(line)
}

func describeEvent(event client.StreamEvent) string {
	if event.Name == "result" {
		mock := models.Mock{}
		if err := event.Decode(&mock); err != nil {
			return err.Error()
		}
		return mock.Result
	}

	var data struct {
		Label string `json:"label"`
	}
	if err := event.Decode(&data); err != nil {
		return event.Name + ":" + string(event.Data)
	}
	return event.Name + ":" + data.Label
}

func testGeneralUpload(client client.Client, stringInArray []string) {
	general := appwrite.NewGeneral(client)
	uploadFile := path.Join("/app", "tests/resources/file.png")
	inputFile := file.NewInputFile(uploadFile, "file.png")

	response, err := general.Upload("string", 123, stringInArray, inputFile)
	if err != nil {
		fmt.Printf("general.Upload => error %v", err)
	}
	fmt.Printf("%s\n", response.Result)
}

func testGeneralDownload(client client.Client) {
	general := appwrite.NewGeneral(client)
	response, err := general.Download()
	if err != nil {
		fmt.Printf("general.Download => error %v", err)
	}
	fmt.Printf("%s\n", string(*response))
}

func testLargeUpload(client client.Client, stringInArray []string) {
	general := appwrite.NewGeneral(client)
	uploadFile := path.Join("/app", "tests/resources/large_file.mp4")
	inputFile := file.NewInputFile(uploadFile, "large_file.mp4")

	response, err := general.Upload("string", 123, stringInArray, inputFile)
	if err != nil {
		fmt.Printf("general.Upload => error %v\n", err)
	}
	fmt.Printf("%s\n", response.Result)
}

func testGenericUpload(client client.Client) {
	general := appwrite.NewGeneral(client)
	inputFile := file.NewInputFile(path.Join("/app", "tests/resources/file.png"), "file.png")

	response, err := general.UploadGeneric(inputFile)
	if err != nil {
		fmt.Printf("general.UploadGeneric => error %v\n", err)
		return
	}
	var profile struct {
		Prefs map[string]interface{} `json:"prefs"`
	}
	if err := response.Decode(&profile); err != nil {
		fmt.Printf("general.UploadGeneric => decode error %v\n", err)
		return
	}
	fmt.Printf("%s\n", profile.Prefs["result"])
}

func testQueries(client client.Client) {
	fmt.Println(query.Equal("released", true))
	fmt.Println(query.Equal("title", []interface{}{"Spiderman", "Dr. Strange"}))
	fmt.Println(query.NotEqual("title", "Spiderman"))
	fmt.Println(query.NotEqual("statusCode", []int{200, 201}))
	fmt.Println(query.LessThan("releasedYear", 1990))
	fmt.Println(query.GreaterThan("releasedYear", 1990))
	fmt.Println(query.Search("name", "john"))
	fmt.Println(query.IsNull("name"))
	fmt.Println(query.IsNotNull("name"))
	fmt.Println(query.Between("age", 50, 100))
	fmt.Println(query.Between("age", 50.5, 100.5))
	fmt.Println(query.Between("name", "Anna", "Brad"))
	fmt.Println(query.StartsWith("name", "Ann"))
	fmt.Println(query.EndsWith("name", "nne"))
	fmt.Println(query.Select([]interface{}{"name", "age"}))
	fmt.Println(query.OrderAsc("title"))
	fmt.Println(query.OrderDesc("title"))
	fmt.Println(query.OrderRandom())
	fmt.Println(query.CursorAfter("my_movie_id"))
	fmt.Println(query.CursorBefore("my_movie_id"))
	fmt.Println(query.Limit(50))
	fmt.Println(query.Offset(20))
	fmt.Println(query.Contains("title", "Spider"))
	fmt.Println(query.Contains("labels", "first"))
	fmt.Println(query.ContainsAny("labels", []interface{}{"first", "second"}))
	fmt.Println(query.ContainsAll("labels", []interface{}{"first", "second"}))

	// New query methods
	fmt.Println(query.NotContains("title", "Spider"))
	fmt.Println(query.NotSearch("name", "john"))
	fmt.Println(query.NotBetween("age", 50, 100))
	fmt.Println(query.NotStartsWith("name", "Ann"))
	fmt.Println(query.NotEndsWith("name", "nne"))
	fmt.Println(query.CreatedBefore("2023-01-01"))
	fmt.Println(query.CreatedAfter("2023-01-01"))
	fmt.Println(query.CreatedBetween("2023-01-01", "2023-12-31"))
	fmt.Println(query.UpdatedBefore("2023-01-01"))
	fmt.Println(query.UpdatedAfter("2023-01-01"))
	fmt.Println(query.UpdatedBetween("2023-01-01", "2023-12-31"))

	// Spatial Distance query tests
	fmt.Println(query.DistanceEqual("location", []interface{}{[]interface{}{40.7128, -74}, []interface{}{40.7128, -74}}, 1000, true))
	fmt.Println(query.DistanceEqual("location", []interface{}{40.7128, -74}, 1000, true))
	fmt.Println(query.DistanceNotEqual("location", []interface{}{40.7128, -74}, 1000, true))
	fmt.Println(query.DistanceNotEqual("location", []interface{}{40.7128, -74}, 1000, true))
	fmt.Println(query.DistanceGreaterThan("location", []interface{}{40.7128, -74}, 1000, true))
	fmt.Println(query.DistanceGreaterThan("location", []interface{}{40.7128, -74}, 1000, true))
	fmt.Println(query.DistanceLessThan("location", []interface{}{40.7128, -74}, 1000, true))
	fmt.Println(query.DistanceLessThan("location", []interface{}{40.7128, -74}, 1000, true))
	fmt.Println(query.VectorDot("embedding", []float64{0.1, 0.2, 0.3}))
	fmt.Println(query.VectorCosine("embedding", []float64{0.1, 0.2, 0.3}))
	fmt.Println(query.VectorEuclidean("embedding", []float64{0.1, 0.2, 0.3}))

	// Spatial query tests
	fmt.Println(query.Intersects("location", []interface{}{40.7128, -74}))
	fmt.Println(query.NotIntersects("location", []interface{}{40.7128, -74}))
	fmt.Println(query.Crosses("location", []interface{}{40.7128, -74}))
	fmt.Println(query.NotCrosses("location", []interface{}{40.7128, -74}))
	fmt.Println(query.Overlaps("location", []interface{}{40.7128, -74}))
	fmt.Println(query.NotOverlaps("location", []interface{}{40.7128, -74}))
	fmt.Println(query.Touches("location", []interface{}{40.7128, -74}))
	fmt.Println(query.NotTouches("location", []interface{}{40.7128, -74}))
	fmt.Println(query.Contains("location", []interface{}{[]interface{}{40.7128, -74}, []interface{}{40.7128, -74}}))
	fmt.Println(query.NotContains("location", []interface{}{[]interface{}{40.7128, -74}, []interface{}{40.7128, -74}}))
	fmt.Println(query.Equal("location", []interface{}{[]interface{}{40.7128, -74}, []interface{}{40.7128, -74}}))
	fmt.Println(query.NotEqual("location", []interface{}{[]interface{}{40.7128, -74}, []interface{}{40.7128, -74}}))
	
	fmt.Println(query.Or([]string{
		query.Equal("released", true),
		query.LessThan("releasedYear", 1990),
	}))
	fmt.Println(query.And([]string{
		query.Equal("released", false),
		query.GreaterThan("releasedYear", 2015),
	}))

	// regex, exists, notExists, elemMatch
	fmt.Println(query.Regex("name", "pattern.*"))
	fmt.Println(query.Exists([]interface{}{"attr1", "attr2"}))
	fmt.Println(query.NotExists([]interface{}{"attr1", "attr2"}))
	fmt.Println(query.ElemMatch("friends", []string{
		query.Equal("name", "Alice"),
		query.GreaterThan("age", 18),
	}))
	fmt.Println(query.Relationship("comments", []string{
		query.Equal("approved", true),
		query.Limit(2),
	}))
	general := appwrite.NewGeneral(client)
	queries := []string{
		query.Count("*", "total"),
		query.Join("orders", "$id", "customerId", "=", ""),
		query.GroupBy([]interface{}{"status"}),
		query.Distinct(),
		query.Covers("location", []interface{}{1, 2}),
		query.CountDistinct("year", "uniqueYears"),
		query.Sum("price", "total"),
		query.Avg("price", "avgPrice"),
		query.Min("price", "lowest"),
		query.Max("price", "highest"),
		query.Stddev("price", "sd"),
		query.StddevPop("price", "sdp"),
		query.StddevSamp("price", "sds"),
		query.Variance("price", "var"),
		query.VarPop("price", "vp"),
		query.VarSamp("price", "vs"),
		query.BitAnd("flags", "band"),
		query.BitOr("flags", "bor"),
		query.BitXor("flags", "bxor"),
		query.Having([]string{query.GreaterThan("total", 1)}),
		query.LeftJoin("orders", "$id", "customerId", "=", "ord"),
		query.RightJoin("orders", "$id", "customerId", "=", ""),
		query.FullOuterJoin("orders", "$id", "customerId", "=", ""),
		query.CrossJoin("orders", "ord"),
		query.On("$id", "customerId", ""),
		query.LeftJoinOn("orders", "ord", []string{
			query.On("$id", "customerId", ""),
			query.Equal("ord.status", "paid"),
		}),
		query.NotCovers("location", []interface{}{1, 2}),
		query.SpatialEquals("location", []interface{}{1, 2}),
		query.NotSpatialEquals("location", []interface{}{1, 2}),
	}
	queries = append(queries, query.Page(2, 10)...)
	queries = append(queries, query.NewBuilder().Limit(1).Build()...)
	queryTransport, err := general.ListRows(general.WithListRowsQueries(queries))
	if err != nil {
		fmt.Printf("general.ListRows => error %v", err)
	}
	fmt.Println(queryTransport.Result)
}

func testPermissionHelpers() {
	fmt.Println(permission.Read(role.Any()))
	fmt.Println(permission.Write(role.User(id.Custom("userid"), "")))
	fmt.Println(permission.Create(role.Users("")))
	fmt.Println(permission.Update(role.Guests()))
	fmt.Println(permission.Delete(role.Team("teamId", "owner")))
	fmt.Println(permission.Delete(role.Team("teamId", "")))
	fmt.Println(permission.Create(role.Member("memberId")))
	fmt.Println(permission.Update(role.Users("verified")))
	fmt.Println(permission.Update(role.User(id.Custom("userid"), "unverified")))
	fmt.Println(permission.Create(role.Label("admin")))
}

func testIdHelpers() {
	fmt.Println(id.Unique())
	fmt.Println(id.Custom("custom_id"))
}

func testTopicHelpers() {
	fmt.Println(topic.Path([]string{"user", "123", "notification"}))
	fmt.Println(topic.Path([]string{"org", "42", "user", "123"}).Path([]string{"notification"}))
	cases := []struct {
		name   string
		levels []string
	}{
		{"empty path", []string{}},
		{"empty level", []string{"user", ""}},
		{"slash", []string{"user/123"}},
		{"plus", []string{"user", "a+b"}},
		{"hash", []string{"user", "#"}},
		{"nul", []string{"user", "a\x00b"}},
	}
	for _, c := range cases {
		if topicPanics(c.levels) {
			fmt.Printf("Topic %s:passed\n", c.name)
		} else {
			fmt.Printf("Topic %s:failed\n", c.name)
		}
	}
}

func topicPanics(levels []string) (panicked bool) {
	defer func() {
		if recover() != nil {
			panicked = true
		}
	}()
	topic.Path(levels)
	return false
}

func testOperatorHelpers() {
	fmt.Println(operator.Increment(1))
	fmt.Println(operator.Increment(5, 100))
	fmt.Println(operator.Decrement(1))
	fmt.Println(operator.Decrement(3, 0))
	fmt.Println(operator.Multiply(2))
	fmt.Println(operator.Multiply(3, 1000))
	fmt.Println(operator.Divide(2))
	fmt.Println(operator.Divide(4, 1))
	fmt.Println(operator.Modulo(5))
	fmt.Println(operator.Power(2))
	fmt.Println(operator.Power(3, 100))
	fmt.Println(operator.ArrayAppend([]interface{}{"item1", "item2"}))
	fmt.Println(operator.ArrayPrepend([]interface{}{"first", "second"}))
	fmt.Println(operator.ArrayInsert(0, "newItem"))
	fmt.Println(operator.ArrayRemove("oldItem"))
	fmt.Println(operator.ArrayUnique())
	fmt.Println(operator.ArrayIntersect([]interface{}{"a", "b", "c"}))
	fmt.Println(operator.ArrayDiff([]interface{}{"x", "y"}))
	fmt.Println(operator.ArrayFilter(operator.ConditionEqual, "test"))
	fmt.Println(operator.StringConcat("suffix"))
	fmt.Println(operator.StringReplace("old", "new"))
	fmt.Println(operator.Toggle())
	fmt.Println(operator.DateAddDays(7))
	fmt.Println(operator.DateSubDays(3))
	fmt.Println(operator.DateSetNow())
}

func printResponse(err error) {
	var appwriteError *client.AppwriteError
	if errors.As(err, &appwriteError) {
		fmt.Println(appwriteError.GetResponse())
	}
}
