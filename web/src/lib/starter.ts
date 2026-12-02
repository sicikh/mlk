/**
 * The program the editor opens with: the language in one file.
 *
 * It is the tour a person reads first — functions, data types, classes and impls,
 * pattern matching, generics, a `local`, a lambda, a pipeline, and the containers of
 * the library — with Fibonacci kept inside it as the running example. The comments are
 * the tour; the code is the language the compiler accepts, so the panels beside the
 * editor have something to show before anybody types.
 */
export const STARTER = `// MLK в одном файле.
//
// Модуль — это список объявлений. Стандартная библиотека — это prelude: \`Int\`,
// \`Bool\`, \`String\`, \`Unit\`, \`Option\`, \`Result\`, \`List\`, классы \`Eq\`, \`Ord\` и
// \`Show\`, а также функции печати доступны без импорта.

// Функция: имя, параметры, необязательный тип результата и \`= expr\`.
fun double(value: Int): Int =
    value * 2

// \`if\` — это выражение; \`elif\` и \`else\` — его другие ветви.
fun absolute(value: Int): Int =
    if value < 0 then -value else value

// Рекурсивная функция: классический Фибоначчи, где два числа рекурсии
// передаются в аргументах.
fun fib(n : Int) : Int =
    fib-aux(n, 0, 1)

fun fib-aux(n : Int, a : Int, b : Int) : Int =
    if n == 0 then
        a
    else
        fib-aux(n - 1, b, a + b)

// Тип данных: конструкторы с полями и предложение \`deriving\` для \`Eq\` и \`Show\`.
// Компилятор пишет реализации, поэтому значения типа можно сравнивать и показывать.
data Color = Red | Green | Blue
    deriving color-eq : Eq,
             color-show : Show

// Сопоставление с образцом разбирает значение. Ведущую черту можно не писать.
fun color-name(color: Color): String =
    match color with
    | Color::Red => "red"
    | Color::Green => "green"
    | Color::Blue => "blue"
    end

// Обобщённый тип данных. Выведенная реализация несёт с собой параметры типа.
data Box[a] = Box(value: a)
    deriving box-eq : Eq,
             box-show : Show

// Функция может связать нужный ей класс: словарь передаётся там, где происходит вызов.
fun show-box[a]{show-a : Show[a]}(box: Box[a]): String =
    string-append("Box(", string-append(Show::show{show-a}(box.value), ")"))

// Свой класс: \`size\` обязателен, у \`is-empty\` есть значение по умолчанию.
class Size[a] =
    required (size)
    fun size(x: a): Int = 0
    fun is-empty(x: a): Bool = size(x) == 0
end

data Bag = Bag(count: Int)

// Реализация заполняет обязательный член.
impl size-bag : Size[Bag] =
    fun size(bag: Bag): Int = bag.count
end

// Функция с аргументом \`impl\` скрывает тип за классом.
fun describe-size(x: impl Size): String =
    if Size::is-empty{x}(x) then "empty" else "not empty"

// Псевдоним типа даёт типу имя, не создавая новый.
type Count = Int

// Локальная функция видна в выражении после \`in\`.
fun square-plus-one(value: Count): Int =
    local
        fun square(x: Int): Int = x * x
    in
        square(value) + 1

// Лямбда — это функция, записанная там, где ожидается значение.
fun add-one(value: Int): Int =
    let add = fn(x: Int) => x + value in
    add(1)

// Конвейер передаёт значение на место, записанное как \`_\`, среди аргументов.
fun pipeline(value: Int): Int =
    value |> double(_) |> absolute(_)

// Список — это тип данных из библиотеки: \`Nil\` завершает его, а \`Cons\` хранит голову.
fun total(values: List[Int]): Int =
    match values with
    | List::Nil => 0
    | List::Cons(head, tail) => head + total(tail)
    end

// \`Option\` — значение, которого может не быть, а \`Result\` — значение, которое может быть ошибкой.
fun first-plus-one(values: List[Int]): Int =
    match values with
    | List::Nil => 0
    | List::Cons(head, _) =>
        let found = Option::Some(head) in
        match found with
        | Option::Some(value) => value + 1
        | Option::None => 0
        end
    end

// Локальная реализация — словарь, видимый только в своём блоке.
fun local-show(): String =
    local impl show-local : Show[Color] =
        fun show(x: Color): String = "a color"
    end in
    Show::show{show-local}(Color::Red)

// Любая запускаемая программа начинается с функции \`#[entry]\`.
#[entry]
pub fun main(): Unit =
    let five = print-int(fib(5)) in
    let red = print-bool(color-name(Color::Red) == "red") in
    let boxed = print-bool(show-box(Box(42)) == "Box(42)") in
    let sized = print-bool(describe-size(Bag(0)) == "empty") in
    let summed = print-int(total(List::Cons(1, List::Cons(2, List::Cons(3, List::Nil))))) in
    let summed-again = print-int(first-plus-one(List::Cons(41, List::Nil))) in
    let piped = print-int(pipeline(-21)) in
    let squared = print-int(square-plus-one(9)) in
    let added = print-int(add-one(41)) in
    print-bool(local-show() == "a color")
`;
