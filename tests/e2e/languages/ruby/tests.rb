require_relative '../../sdks/ruby/lib/appwrite'
require 'timeout'

include Appwrite
include Appwrite::Enums

client = Client.new
client.add_header('Origin', 'http://localhost')
client.set_project('console')

foo = Foo.new(client)
bar = Bar.new(client)
general = General.new(client)

puts ''
puts 'Test Started'
sdk_headers = client.get_headers
puts "x-sdk-name: #{sdk_headers['x-sdk-name']}; x-sdk-platform: #{sdk_headers['x-sdk-platform']}; x-sdk-language: #{sdk_headers['x-sdk-language']}; x-sdk-version: #{sdk_headers['x-sdk-version']}"

# Foo

response = foo.get(x: 'string', y: 123, z: ['string in array'])
puts response.result

response = foo.post(x: 'string', y: 123, z: ['string in array'])
puts response.result

response = foo.put(x: 'string', y: 123, z: ['string in array'])
puts response.result

response = foo.patch(x: 'string', y: 123, z: ['string in array'])
puts response.result

response = foo.delete(x: 'string', y: 123, z: ['string in array'])
puts response.result

# Bar

response = bar.get(required: 'string', default: 123, z: ['string in array'])
puts response.result

response = bar.post(required: 'string', default: 123, z: ['string in array'])
puts response.result

response = bar.put(required: 'string', default: 123, z: ['string in array'])
puts response.result

response = bar.patch(required: 'string', default: 123, z: ['string in array'])
puts response.result

response = bar.delete(required: 'string', default: 123, z: ['string in array'])
puts response.result

# General

# A redirect is reported as an error, not followed with the API key.
begin
    general.redirect()
    raise 'A redirect was followed'
rescue Appwrite::Exception => error
    puts "#{error.code}:#{error.message}"
end

[['', '0'], ['0', '']].each do |id, plain|
    begin
        general.validate_path(id: id, plain: plain)
        raise 'Empty path parameter was accepted'
    rescue Appwrite::Exception => error
        puts error.message
    end
end
puts general.validate_path(id: '0', plain: '0').result

# The mock routes are registered at the encoded paths, so each call only reaches its route
# if the ID is escaped as one segment.
puts general.get_path(path_id: 'grant/special&id').result
puts general.get_path(path_id: '../grant?special=id#x y%').result
puts general.get_path(path_id: 'unique()').result
['.', '..'].each do |id|
    begin
        general.get_path(path_id: id)
        raise 'Dot path segment was accepted'
    rescue Appwrite::Exception => error
        puts error.message
    end
end

zone = Plaintext.new(client).get_zone
raise "Expected zone text as String, got #{zone.class}" unless zone.is_a?(String)
print zone, "\n"
puts general.get_mixed.result
plaintext = Plaintext.new(client)
print plaintext.import_zone(records: 'www 3600 IN A 192.0.2.1'), "\n"
print plaintext.import_zone(records: 'www 3600 IN A 192.0.2.1', zone: InputFile.from_path('./tests/resources/file.png')), "\n"

puts general.get_union(type: 'shared').result

message = 'conversation without a required file'
puts general.optional_upload(message: message).result
puts general.optional_upload(message: message, attachment: InputFile.from_path('./tests/resources/file.png')).result
puts general.optional_upload(message: message, metadata: { 'source' => 'sdk', 'uri' => 'café' }).result
puts general.optional_upload(message: message, attachment: InputFile.from_path('./tests/resources/file.png'), metadata: { 'source' => 'sdk', 'uri' => 'café' }).result

begin
    response = general.upload(x: 'string', y: 123, z:['string in array'], file: InputFile.from_path('./tests/resources/file.png'))
    puts response.result
rescue => e
    puts e
end

begin
    response = general.upload(x: 'string', y: 123, z:['string in array'], file: InputFile.from_path('./tests/resources/large_file.mp4'))
    puts response.result
rescue => e
    puts e
end

begin
    string = IO.read('./tests/resources/file.png')
    response = general.upload(x: 'string', y: 123, z:['string in array'], file: InputFile.from_string(string, filename:'file.png', mime_type: 'image/png'))
    puts response.result
rescue => e
    puts e
end

begin
    string = IO.read('./tests/resources/large_file.mp4')
    response = general.upload(x: 'string', y: 123, z:['string in array'], file: InputFile.from_string(string, filename:'large_file.mp4', mime_type: 'video/mp4'))
    puts response.result
rescue => e
    puts e
end

begin
    response = general.upload(x: 'string', y: 123, z:['string in array'], file: InputFile.from_string("\0" * (5 * 1024 * 1024), filename: 'boundary.bin', mime_type: 'application/octet-stream'))
    puts response.result
rescue => e
    puts e
end

begin
    response = general.upload_generic(file: InputFile.from_path('./tests/resources/file.png'))
    puts response.prefs.data['result']
rescue => e
    puts e
end

puts general.download.body

response = general.enum(mock_type: MockType::FIRST)
puts response.result

# Request model tests
response = general.create_player(player: {id: 'player1', name: 'John Doe', score: 100})
puts response.result

response = general.create_players(players: [
    {id: 'player1', name: 'John Doe', score: 100},
    {id: 'player2', name: 'Jane Doe', score: 200}
])
puts response.result

preset = general.get_preset()
puts "preset: name=#{preset.name}, count=#{preset.count}, enabled=#{preset.enabled}"
general.list_presets().presets.each do |item|
    puts "preset: name=#{item.name}, count=#{item.count}, enabled=#{item.enabled}"
end
puts "empty presets: #{general.list_empty_presets().presets.length}"
puts "preset verified: #{preset.verified.nil? ? 'null' : preset.verified}"
puts "preset scopes: #{(preset.scopes || []).join(',')}"

begin
    general.error400()
rescue Exception => error
    puts error.message
    puts error.response
end

begin
    general.error500()
rescue Exception => error
    puts error.message
    puts error.response
end

begin
    general.error502()
rescue Exception => error
    puts error.message
    puts error.response
end

# Streams
streams = Streams.new(client)
describe = lambda do |event|
    next Models::Mock.from(map: event.data).result if event.name == 'result'

    "#{event.name}:#{event.data.is_a?(Hash) ? event.data['label'] : event.data}"
end

streams.create(mode: 'events') do |event|
    puts describe.call(event)
end

begin
    streams.create(mode: 'error').each do |event|
        puts describe.call(event)
    end
rescue Exception => error
    puts "#{error.message}:#{error.code}:#{error.type}"
end

begin
    streams.create(mode: 'refused') do |event|
        puts describe.call(event)
    end
rescue Exception => error
    puts "#{error.message}:#{error.code}"
end

stream = streams.create(mode: 'endless')
stream.each do |event|
    puts describe.call(event)
    break
end
puts streams.get_closed().result

# Stopped from outside, while the block waits for an event that never comes.
begin
    Timeout.timeout(1) do
        streams.create(mode: 'quiet') do |event|
            puts describe.call(event)
        end
    end
rescue Timeout::Error
end
puts streams.get_closed().result

begin
    streams.create(mode: 'dropped') do |event|
        puts describe.call(event)
    end
rescue Appwrite::Exception
    puts 'STREAM_DROPPED:passed'
end

# An error of the block reaches the caller as it was raised.
begin
    streams.create(mode: 'endless') { raise ArgumentError, 'block' }
rescue ArgumentError
end

begin
    client.set_endpoint("htp://cloud.appwrite.io/v1")
rescue Exception => error
    puts error.message
end

general.empty()

url = general.oauth2(
    client_id: 'clientId',
    scopes: ['test'],
    state: '123456',
    success: 'https://localhost',
    failure: 'https://localhost'
)
puts url

# Query helper tests
puts Query.equal('released', [true])
puts Query.equal('title', ['Spiderman', 'Dr. Strange'])
puts Query.not_equal('title', 'Spiderman')
puts Query.not_equal('statusCode', [200, 201])
puts Query.less_than('releasedYear', 1990)
puts Query.greater_than('releasedYear', 1990)
puts Query.search('name', 'john')
puts Query.is_null("name")
puts Query.is_not_null("name")
puts Query.between("age", 50, 100)
puts Query.between("age", 50.5, 100.5)
puts Query.between("name", "Anna", "Brad")
puts Query.starts_with("name", "Ann")
puts Query.ends_with("name", "nne")
puts Query.select(["name", "age"])
puts Query.order_asc("title")
puts Query.order_desc("title")
puts Query.order_random()
puts Query.cursor_after("my_movie_id")
puts Query.cursor_before("my_movie_id")
puts Query.limit(50)
puts Query.offset(20)
puts Query.contains("title", "Spider")
puts Query.contains("labels", "first")
puts Query.contains_any("labels", ["first", "second"])
puts Query.contains_all("labels", ["first", "second"])

# New query methods
puts Query.not_contains("title", "Spider")
puts Query.not_search("name", "john")
puts Query.not_between("age", 50, 100)
puts Query.not_starts_with("name", "Ann")
puts Query.not_ends_with("name", "nne")
puts Query.created_before("2023-01-01")
puts Query.created_after("2023-01-01")
puts Query.created_between('2023-01-01', '2023-12-31')
puts Query.updated_before("2023-01-01")
puts Query.updated_after("2023-01-01")
puts Query.updated_between('2023-01-01', '2023-12-31')

# Spatial Distance query tests
puts Query.distance_equal("location", [[40.7128, -74], [40.7128, -74]], 1000)
puts Query.distance_equal("location", [40.7128, -74], 1000, true)
puts Query.distance_not_equal("location", [40.7128, -74], 1000)
puts Query.distance_not_equal("location", [40.7128, -74], 1000, true)
puts Query.distance_greater_than("location", [40.7128, -74], 1000)
puts Query.distance_greater_than("location", [40.7128, -74], 1000, true)
puts Query.distance_less_than("location", [40.7128, -74], 1000)
puts Query.distance_less_than("location", [40.7128, -74], 1000, true)
puts Query.vector_dot("embedding", [0.1, 0.2, 0.3])
puts Query.vector_cosine("embedding", [0.1, 0.2, 0.3])
puts Query.vector_euclidean("embedding", [0.1, 0.2, 0.3])

# Spatial query tests
puts Query.intersects("location", [40.7128, -74])
puts Query.not_intersects("location", [40.7128, -74])
puts Query.crosses("location", [40.7128, -74])
puts Query.not_crosses("location", [40.7128, -74])
puts Query.overlaps("location", [40.7128, -74])
puts Query.not_overlaps("location", [40.7128, -74])
puts Query.touches("location", [40.7128, -74])
puts Query.not_touches("location", [40.7128, -74])
puts Query.contains("location", [[40.7128, -74], [40.7128, -74]])
puts Query.not_contains("location", [[40.7128, -74], [40.7128, -74]])
puts Query.equal("location", [[40.7128, -74], [40.7128, -74]])
puts Query.not_equal("location", [[40.7128, -74], [40.7128, -74]])

puts Query.or([Query.equal("released", true), Query.less_than("releasedYear", 1990)])
puts Query.and([Query.equal("released", false), Query.greater_than("releasedYear", 2015)])

# New query methods: regex, exists, notExists, elemMatch
puts Query.regex("name", "pattern.*")
puts Query.exists(["attr1", "attr2"])
puts Query.not_exists(["attr1", "attr2"])
puts Query.elem_match("friends", [
  Query.equal("name", "Alice"),
  Query.greater_than("age", 18)
])
puts Query.relationship("comments", [
  Query.equal("approved", true),
  Query.limit(2)
])
query_transport = general.list_rows(queries: [
  Query.count('*', 'total'),
  Query.join('orders', '$id', 'customerId'),
  Query.group_by(['status']),
  Query.distinct(),
  Query.covers('location', [1, 2]),
  Query.count_distinct('year', 'uniqueYears'),
  Query.sum('price', 'total'),
  Query.avg('price', 'avgPrice'),
  Query.min('price', 'lowest'),
  Query.max('price', 'highest'),
  Query.stddev('price', 'sd'),
  Query.stddev_pop('price', 'sdp'),
  Query.stddev_samp('price', 'sds'),
  Query.variance('price', 'var'),
  Query.var_pop('price', 'vp'),
  Query.var_samp('price', 'vs'),
  Query.bit_and('flags', 'band'),
  Query.bit_or('flags', 'bor'),
  Query.bit_xor('flags', 'bxor'),
  Query.having([Query.greater_than('total', 1)]),
  Query.left_join('orders', '$id', 'customerId', '=', 'ord'),
  Query.right_join('orders', '$id', 'customerId'),
  Query.full_outer_join('orders', '$id', 'customerId'),
  Query.cross_join('orders', 'ord'),
  Query.on('$id', 'customerId'),
  Query.left_join('orders', 'ord', [
    Query.on('$id', 'customerId'),
    Query.equal('ord.status', 'paid'),
  ]),
  Query.not_covers('location', [1, 2]),
  Query.spatial_equals('location', [1, 2]),
  Query.not_spatial_equals('location', [1, 2]),
  *Query.page(2, 10),
  Query.builder.limit(1),
])
puts query_transport.result

# Permission & Role helper tests
puts Permission.read(Role.any())
puts Permission.write(Role.user(ID.custom('userid')))
puts Permission.create(Role.users())
puts Permission.update(Role.guests())
puts Permission.delete(Role.team('teamId', 'owner'))
puts Permission.delete(Role.team('teamId'))
puts Permission.create(Role.member('memberId'))
puts Permission.update(Role.users('verified'))
puts Permission.update(Role.user(ID.custom('userid'), 'unverified'))
puts Permission.create(Role.label('admin'))

# ID helper tests
puts ID.unique()
puts ID.custom('custom_id')

# Topic helper tests
puts Topic.path(['user', '123', 'notification'])
puts Topic.path(['org', '42', 'user', '123']).path(['notification'])
[
    ['empty path', []],
    ['empty level', ['user', '']],
    ['slash', ['user/123']],
    ['plus', ['user', 'a+b']],
    ['hash', ['user', '#']],
    ['nul', ['user', "a\0b"]]
].each do |name, levels|
    begin
        Topic.path(levels)
        puts "Topic #{name}:failed"
    rescue ArgumentError
        puts "Topic #{name}:passed"
    end
end

[['page', 1.5, 10], ['per page', 1, 2.5]].each do |name, page, per_page|
    begin
        Query.page(page, per_page)
        puts "Query #{name} fraction:failed"
    rescue ArgumentError
        puts "Query #{name} fraction:passed"
    end
end

# Operator helper tests
puts Operator.increment(1)
puts Operator.increment(5, 100)
puts Operator.decrement(1)
puts Operator.decrement(3, 0)
puts Operator.multiply(2)
puts Operator.multiply(3, 1000)
puts Operator.divide(2)
puts Operator.divide(4, 1)
puts Operator.modulo(5)
puts Operator.power(2)
puts Operator.power(3, 100)
puts Operator.array_append(["item1", "item2"])
puts Operator.array_prepend(["first", "second"])
puts Operator.array_insert(0, "newItem")
puts Operator.array_remove("oldItem")
puts Operator.array_unique()
puts Operator.array_intersect(["a", "b", "c"])
puts Operator.array_diff(["x", "y"])
puts Operator.array_filter(Condition::EQUAL, "test")
puts Operator.string_concat("suffix")
puts Operator.string_replace("old", "new")
puts Operator.toggle()
puts Operator.date_add_days(7)
puts Operator.date_sub_days(3)
puts Operator.date_set_now()

response = general.headers()
puts response.result
