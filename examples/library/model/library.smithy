$version: "2.0"

namespace example.library

use aws.protocols#restJson1

/// Lends the books of a small town library.
@title("Library")
@restJson1
@httpBearerAuth
service Library {
    version: "2026-12-27"
    operations: [
        BorrowBook
        GetBook
        ListBooks
        RemindReaders
        ReturnBook
        SuggestBooks
    ]
    errors: [
        TooManyRequests
    ]
}

// Operations

/// Finds books by their author and genre.
@readonly
@allowedTo("anyone")
@optionalAuth
@http(method: "GET", uri: "/books")
operation ListBooks {
    input := {
        /// Only the books of this author.
        @httpQuery("author")
        author: PersonName

        /// Only the books of this genre.
        @httpQuery("genre")
        genre: Genre

        /// Only the books that can be borrowed now.
        @httpQuery("available")
        available: Boolean = false

        /// What the books are sorted by.
        @httpQuery("order")
        order: Order = "title"

        /// How many books to give at most.
        @httpQuery("limit")
        limit: Limit = 20
    }

    output := {
        @required
        books: Books
    }
}

/// Gives one book.
@readonly
@allowedTo("anyone")
@optionalAuth
@http(method: "GET", uri: "/books/{isbn}")
operation GetBook {
    input := {
        @required
        @httpLabel
        isbn: Isbn
    }

    output := {
        @required
        @httpPayload
        book: Book
    }

    errors: [
        BookNotFound
    ]
}

/// Lends a book to the holder of a card.
@allowedTo("reader")
@http(method: "POST", uri: "/books/{isbn}/loans", code: 201)
operation BorrowBook {
    input := {
        @required
        @httpLabel
        isbn: Isbn

        @required
        card: CardNumber

        /// The secret number that the reader chose for the card.
        @required
        pin: Pin

        /// How to tell the reader that the day is near.
        reminder: Reminder
    }

    output := {
        @required
        loan: LoanId

        /// The day by which the book has to be back.
        @required
        due: Moment
    }

    errors: [
        BookNotFound
        CardNotFound
        BookLent
    ]
}

/// Takes a book back. A second call for the same loan changes nothing.
@idempotent
@allowedTo("reader")
@http(method: "PUT", uri: "/loans/{loan}/return")
operation ReturnBook {
    input := {
        @required
        @httpLabel
        loan: LoanId
    }

    output := {
        /// Whether the book came back after its day.
        @required
        late: Boolean
    }

    errors: [
        LoanNotFound
    ]
}

/// Suggests books that are like those the reader names.
@readonly
@only("mcp")
@allowedTo("anyone")
@optionalAuth
@http(method: "POST", uri: "/suggestions")
operation SuggestBooks {
    input := {
        /// What the reader liked.
        @required
        liked: Subjects

        /// How many books to give at most.
        limit: Limit = 5
    }

    output := {
        @required
        books: Books
    }
}

/// Reminds the readers whose books are due soon.
@only("inside")
@allowedTo("staff")
@http(method: "POST", uri: "/reminders")
operation RemindReaders {
    input := {
        /// The books that are due by this time.
        @required
        dueBy: Moment
    }

    output := {
        /// How many readers were reminded.
        @required
        reminded: Integer
    }
}

// Shapes

/// A book of the library.
structure Book {
    @required
    isbn: Isbn

    @required
    @length(min: 1, max: 300)
    title: String

    @required
    authors: Authors

    @required
    genres: Genres

    /// How many times the book was lent.
    @required
    @range(min: 0, max: 9007199254740991)
    lent: Long

    /// When the library got the book.
    @required
    added: Moment

    /// What the publisher says of the book, in the form it came in.
    details: Document
}

list Books {
    member: Book
}

@length(min: 1, max: 20)
list Authors {
    member: PersonName
}

@uniqueItems
list Genres {
    member: Genre
}

enum Genre {
    /// For readers under twelve.
    CHILDREN = "children"

    CRIME = "crime"
    HISTORY = "history"
    POETRY = "poetry"
}

enum Order {
    TITLE = "title"

    /// The newest first.
    ADDED = "added"
}

/// How to tell a reader that the day of a book is near.
structure Reminder {
    /// How many days before.
    @range(min: 1, max: 14)
    days: Integer = 3

    channel: Channel = "letter"
}

enum Channel {
    LETTER = "letter"
    PHONE = "phone"
}

/// Something that a reader may like.
union Subject {
    /// A book of the library.
    book: Isbn

    author: PersonName
    genre: Genre
}

@length(min: 1, max: 10)
list Subjects {
    member: Subject
}

@range(min: 1, max: 100)
integer Limit

@length(min: 1, max: 200)
string PersonName

/// The number of a book, 13 digits.
@pattern("^97[89][0-9]{10}$")
string Isbn

/// The number on the card of a reader.
@sensitive
@pattern("^[0-9]{8}$")
string CardNumber

@sensitive
@range(min: 0, max: 9999)
integer Pin

@pattern("^[a-z0-9]{12}$")
string LoanId

@timestampFormat("date-time")
timestamp Moment

// Errors. Two that share a status differ in their members, so that a caller over HTTP
// can tell them apart.

/// The library has no such book.
@error("client")
@httpError(404)
structure BookNotFound {
    @required
    message: String

    @required
    isbn: Isbn
}

/// There is no such card, or its secret number is another.
@error("client")
@httpError(404)
structure CardNotFound {
    @required
    message: String

    /// Where the library gives out cards.
    @required
    desk: String
}

/// Someone else has the book.
@error("client")
@httpError(409)
structure BookLent {
    @required
    message: String

    /// The day by which the book has to be back.
    due: Moment
}

/// There is no such loan.
@error("client")
@httpError(404)
structure LoanNotFound {
    @required
    message: String
}

/// The caller asks too often and may try again later.
@error("client")
@httpError(429)
@retryable(throttling: true)
structure TooManyRequests {
    @required
    message: String
}
