$version: "2.1"

namespace example.library

use aws.protocols#restJson1
use smithy.openapi#specificationExtension

// Each trait stands in every place that a contract has for it, and its value names the
// place, so that a lost one is seen.

@trait
string mark

/// The plugin writes this one itself, but not in every place.
@trait
@specificationExtension(as: "x-shown")
string shown

/// And this one under a name that it makes up.
@trait
@specificationExtension
structure shownWithoutName {}

@trait
structure staffOnly {}

/// Its value is the only one of the member `code`: the tests name it as a constant.
@trait
string code

/// says: service
@title("title: service")
@tags(["public"])
@externalDocumentation(Home: "https://example.com/library")
@deprecated
@mark("service")
@shown("service")
@restJson1
@httpBearerAuth
@httpApiKeyAuth(name: "X-Card", in: "header")
@auth([httpBearerAuth])
service Library {
    version: "2026-12-27"
    operations: [
        AddBook
        FindBooks
        GetBook
        CloseLibrary
    ]
    errors: [
        Closed
        LibraryBroken
        example.shop#Unpaid
    ]
    rename: {
        "example.shop#Person": "ShopPerson"
    }
}

/// says: operation
@title("title: operation")
@mark("operation")
@shown("operation")
@staffOnly
@idempotent
@deprecated(message: "Books come by themselves.", since: "2026-12-01")
@http(method: "PUT", uri: "/books/{isbn}", code: 201)
operation AddBook {
    input: AddBookInput
    output: AddBookOutput
    errors: [
        BookThere
        BookTooOld
        Closed
    ]
}

/// says: input
@title("title: input")
@mark("input")
@shown("input")
@input
structure AddBookInput {
    /// says: label
    @mark("label")
    @shown("label")
    @required
    @httpLabel
    isbn: Isbn

    /// says: query
    @title("title: query")
    @mark("query")
    @shown("query")
    @deprecated
    @httpQuery("genre")
    genreOfShelf: Genre = "crime"

    /// says: query with the name of the label
    @mark("query with the name of the label")
    @httpQuery("isbn")
    instead: String

    /// says: header
    @mark("header")
    @shown("header")
    @recommended(reason: "It ties the lines of a log together.")
    @httpHeader("X-Request")
    request: String

    /// says: text
    @title("title: text")
    @mark("text")
    @shown("text")
    @deprecated(since: "2026-12-02")
    @jsonName("bookTitle")
    title: String

    /// says: secret
    pin: Pin

    /// says: number
    @unstable
    copies: Copies = 2

    /// says: number with a limit that takes the place of that of its shape
    @range(min: 5)
    many: Copies

    /// says: string with a limit that takes the place of that of its shape
    @length(min: 3)
    shortName: ShortName

    /// says: flag
    @internal
    @since("2026-01-01")
    lent: Boolean = false

    /// says: member to enum
    @mark("member to enum")
    @shown("member to enum")
    genre: Genre = "poetry"

    /// says: member to structure
    @title("title: member to structure")
    @mark("member to structure")
    @shown("member to structure")
    @shownWithoutName
    @deprecated(message: "Name the author in the title.")
    author: Person

    /// says: member to union
    @mark("member to union")
    size: Size

    /// says: member to map
    @mark("member to map")
    names: Names

    /// says: member to list
    @mark("member to list")
    shelves: Shelves = []

    /// says: member to a list with words of its own
    readers: Readers

    /// says: member to number of an enum
    stars: Stars = 1

    size2: Size

    /// says: member to a list in its place
    words: [String]

    anything: Document

    added: Moment
}

@mark("output")
@sensitive
@output
structure AddBookOutput {
    /// says: header of the answer
    @mark("header of the answer")
    @required
    @httpHeader("Location")
    place: String

    /// says: member of the answer
    @mark("member of the answer")
    copies: Copies
}

/// says: error
@mark("error")
@shown("error")
@retryable(throttling: true)
@error("client")
@httpError(409)
structure BookThere {
    /// says: member of the error
    @mark("member of the error")
    message: String

    @required
    shelf: String
}

@mark("second error with one status")
@error("client")
@httpError(409)
structure BookTooOld {
    message: String

    @required
    year: Integer
}

/// says: error of the operation and of the service, without a body
@deprecated(message: "The library never closes.")
@mark("error of the operation and of the service")
@error("client")
@httpError(423)
structure Closed {}

@error("server")
structure LibraryBroken {
    message: String
}

@readonly
@auth([])
@http(method: "GET", uri: "/books")
operation FindBooks {
    input: FindBooksInput
    output: FindBooksOutput
}

/// says: input without a body
@mark("input without a body")
@input
structure FindBooksInput {
    @httpQuery("limit")
    limit: Copies = 20

    @httpQuery("shelf")
    shelves: Shelves

    @httpQuery("number")
    number: OldNumber
}

/// says: output with a payload
@deprecated
@mark("output with a payload")
@output
structure FindBooksOutput {
    /// says: payload
    @mark("payload")
    @httpPayload
    author: Person
}

@readonly
@optionalAuth
@http(method: "GET", uri: "/books/{isbn}")
operation GetBook {
    input := {
        @required
        @httpLabel
        isbn: Isbn
    }

    output := {
        author: Person
        seller: example.shop#Person
        everything: Everything
        old: OldNumber
    }

    // All of one status, each apart from the others by a value that it always has.
    errors: [
        BookEaten
        BookLost
        BookSold
        ShelfGone
    ]
}

@code("BOOK_EATEN")
@error("client")
@httpError(410)
structure BookEaten {
    @required
    code: String

    message: String
}

/// says: structure with a constant
@code("BOOK_LOST")
@error("client")
@httpError(410)
structure BookLost {
    /// says: constant beside a reference
    @mark("constant beside a reference")
    @required
    code: LostCode

    message: String
}

@error("client")
@httpError(410)
structure BookSold {
    @required
    code: SoldCode

    message: String
}

@error("client")
@httpError(410)
structure ShelfGone {
    @required
    shelf: String

    message: String
}

enum LostCode {
    BOOK_LOST
    SHELF_LOST
}

enum SoldCode {
    BOOK_SOLD
    SHELF_SOLD
}

@auth([httpApiKeyAuth])
@http(method: "POST", uri: "/close", code: 204)
operation CloseLibrary {
    input: Unit
    output: Unit
}

/// says: string
@mark("string")
@pattern("^97[89][0-9]{10}$")
string Isbn

@mark("secret string")
@sensitive
string Pin

/// says: whole number
@mark("whole number")
@range(min: 1, max: 100)
integer Copies

@deprecated
string OldNumber

@length(max: 10)
string ShortName

@timestampFormat("date-time")
timestamp Moment

/// says: enum with a default
@default("paper")
enum Cover {
    PAPER = "paper"
    LEATHER = "leather"
}

/// says: enum
@title("title: enum")
@mark("enum")
@shown("enum")
enum Genre {
    /// says: value of the enum
    @title("title: value of the enum")
    @mark("value of the enum")
    @shown("value of the enum")
    @deprecated(message: "Nobody reads it.")
    CRIME = "crime"

    POETRY = "poetry"
}

intEnum Stars {
    ONE = 1

    /// says: number of the enum
    TWO = 2
}

/// says: structure
@title("title: structure")
@mark("structure")
@shown("structure")
@sensitive
structure Person {
    /// says: member of the structure
    @mark("member of the structure")
    @shown("member of the structure")
    @required
    @length(min: 1, max: 200)
    name: String

    /// says: member that leads back
    teacher: Person
}

/// says: union
@mark("union")
@shown("union")
union Size {
    /// says: member of the union
    @mark("member of the union")
    @shown("member of the union")
    pages: Integer

    /// says: member of the union to a structure
    @mark("member of the union to a structure")
    like: Person
}

structure Everything {
    bigDecimal: BigDecimal = 0
    bigInteger: BigInteger = 0
    blob: Blob
    byte: Byte = 0
    document: Document
    double: Double = 0.5

    @range(min: 1.0, max: 2.50)
    float2: Double = 2
    float: Float
    long: Long = 9007199254740993
    short: Short
    either: Either

    @range(min: 0, max: 10)
    step: Byte

    @clientOptional
    @required
    noDefault: String = null

    cover: Cover = "paper"

    noDefaultOfItsShape: Cover = null

    @addedDefault
    word: Word = "hello"

    // The plugin calls every secret a password.
    secretBlob: SecretBlob
    secretEnum: SecretEnum
    secretList: SecretList
    secretMap: SecretMap
    secretNumber: SecretNumber
    secretStructure: SecretStructure
    secretTime: SecretTime
    secretUnion: SecretUnion
}

@private
@suppress(["UnstableTrait"])
string Word

union Either {
    @mark("member of the union to nothing")
    none: Unit

    some: String
}

/// says: map
@mark("map")
@shown("map")
@length(max: 10)
map Names {
    /// says: key of the map
    @mark("key of the map")
    key: Isbn

    /// says: value of the map
    @mark("value of the map")
    @shown("value of the map")
    value: Person
}

/// says: list
@mark("list")
@shown("list")
@uniqueItems
list Shelves {
    /// says: item
    @mark("item")
    @shown("item")
    member: Genre
}

@length(min: 1, max: 5)
list Readers {
    /// says: item with a type of its own
    @mark("item with a type of its own")
    member: Person
}

@sensitive
blob SecretBlob

@sensitive
enum SecretEnum {
    HIDDEN
}

@sensitive
list SecretList {
    member: String
}

@sensitive
map SecretMap {
    key: String
    value: String
}

@sensitive
integer SecretNumber

@sensitive
structure SecretStructure {
    pin: Pin
}

@sensitive
@timestampFormat("date-time")
timestamp SecretTime

@sensitive
union SecretUnion {
    pin: Pin
}
