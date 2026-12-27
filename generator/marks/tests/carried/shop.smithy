$version: "2.0"

namespace example.shop

use example.library#mark

@mark("error of another namespace")
@error("client")
@httpError(402)
structure Unpaid {
    message: String
}

// The library has a structure of this name too, so it gives this one another.
@mark("structure under another name")
structure Person {
    @mark("member of a structure under another name")
    like: example.library#Person
}
