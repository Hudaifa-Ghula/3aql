/* 3aql runtime. The generated program defines the aql_text_* messages,
 * aql_source and aql_places before this file. */

/* Functions of the program begin at a multiple of 64. Otherwise a change
 * anywhere in this file moves them, and a function that calls itself can become
 * 14% slower with the same instructions. */
#if defined(__GNUC__)
#define AQL_FUNCTION __attribute__((aligned(64)))
#else
#define AQL_FUNCTION
#endif

/* Writing bytes */

static _Noreturn void aql_stop(void)
{
    exit(1);
}

#if defined(_WIN32)

/* A console gets UTF-16, so Arabic does not depend on the active code page. */
static bool aql_write_console(HANDLE handle, const unsigned char *data, size_t length)
{
    WCHAR wide[4096];
    while (length > 0) {
        size_t chunk = length < 4096 ? length : 4096;
        /* Never split a UTF-8 sequence between two chunks. */
        while (chunk < length && chunk > 1 && (data[chunk] & 0xC0) == 0x80) {
            chunk--;
        }
        int count = MultiByteToWideChar(CP_UTF8, 0, (const char *)data, (int)chunk, wide, 4096);
        if (count <= 0) {
            return false;
        }
        int done = 0;
        while (done < count) {
            DWORD written = 0;
            if (!WriteConsoleW(handle, wide + done, (DWORD)(count - done), &written, NULL) || written == 0) {
                return false;
            }
            done += (int)written;
        }
        data += chunk;
        length -= chunk;
    }
    return true;
}

static bool aql_is_console(bool error)
{
    DWORD mode;
    return GetConsoleMode(GetStdHandle(error ? STD_ERROR_HANDLE : STD_OUTPUT_HANDLE), &mode) != 0;
}

/* Files and pipes get the exact bytes, with no newline translation. */
static bool aql_write(bool error, const unsigned char *data, size_t length)
{
    HANDLE handle = GetStdHandle(error ? STD_ERROR_HANDLE : STD_OUTPUT_HANDLE);
    if (handle == NULL || handle == INVALID_HANDLE_VALUE) {
        return false;
    }
    if (aql_is_console(error)) {
        return aql_write_console(handle, data, length);
    }
    while (length > 0) {
        DWORD chunk = length < 0x100000 ? (DWORD)length : 0x100000;
        DWORD written = 0;
        if (!WriteFile(handle, data, chunk, &written, NULL) || written == 0) {
            return false;
        }
        data += written;
        length -= written;
    }
    return true;
}

#else

static bool aql_is_console(bool error)
{
    return isatty(error ? 2 : 1) != 0;
}

static bool aql_write(bool error, const unsigned char *data, size_t length)
{
    FILE *stream = error ? stderr : stdout;
    return fwrite(data, 1, length, stream) == length && fflush(stream) == 0;
}

#endif

static void aql_error_bytes(const unsigned char *data, size_t length)
{
    aql_write(true, data, length);
}

#define AQL_ERROR(message) aql_error_bytes(message, sizeof message)

/* Standard output is buffered. It is flushed when the program ends, before an
 * error message, and after each statement on a console. An editor that shows a
 * pipe to a person sets AQL_LIVE_OUTPUT to get the same. */

static unsigned char aql_buffer[65536];
static size_t aql_buffered = 0;
static bool aql_line_output = false;

/* Called once at the start. */
static void aql_begin_output(void)
{
    aql_line_output = aql_is_console(false) || getenv("AQL_LIVE_OUTPUT") != NULL;
}

static bool aql_try_flush(void)
{
    size_t length = aql_buffered;
    aql_buffered = 0;
    return length == 0 || aql_write(false, aql_buffer, length);
}

/* Number of bytes at the end of `data` that begin an unfinished character. */
static size_t aql_unfinished(const unsigned char *data, size_t length)
{
    for (size_t back = 1; back <= 3 && back <= length; back++) {
        unsigned char byte = data[length - back];
        if (byte >= 0xC0) {
            size_t size = byte >= 0xF0 ? 4 : byte >= 0xE0 ? 3 : 2;
            return size > back ? back : 0;
        }
        if (byte < 0x80) {
            return 0;
        }
    }
    return 0;
}

static void aql_flush(void)
{
    if (!aql_try_flush()) {
        AQL_ERROR(aql_text_write_failed);
        aql_stop();
    }
}

static void aql_put(const unsigned char *data, size_t length)
{
    while (length > 0) {
        size_t room = sizeof aql_buffer - aql_buffered;
        size_t part = length < room ? length : room;
        memcpy(aql_buffer + aql_buffered, data, part);
        aql_buffered += part;
        data += part;
        length -= part;
        if (aql_buffered == sizeof aql_buffer) {
            /* A console converts each part alone, so keep characters whole. */
            size_t kept = aql_unfinished(aql_buffer, aql_buffered);
            aql_buffered -= kept;
            aql_flush();
            memmove(aql_buffer, aql_buffer + sizeof aql_buffer - kept, kept);
            aql_buffered = kept;
        }
    }
}

/* Ends one output statement. A console shows it at once. */
static void aql_end_output(bool line)
{
    if (line) {
        aql_put((const unsigned char *)"\n", 1);
    }
    if (aql_line_output) {
        aql_flush();
    }
}

/* Failures while running. A place is an index into aql_places. */

static void aql_error_number(int64_t number)
{
    char digits[24];
    int length = snprintf(digits, sizeof digits, "%lld", (long long)number);
    aql_error_bytes((const unsigned char *)digits, (size_t)length);
}

/* Code, file and position. The caller adds the message and stops. */
static void aql_fail_header(const char *code, int place)
{
    aql_try_flush();
    AQL_ERROR(aql_text_error);
    aql_error_bytes((const unsigned char *)code, strlen(code));
    AQL_ERROR(aql_text_in);
    aql_error_bytes(aql_source, sizeof aql_source - 1);
    AQL_ERROR(aql_text_line);
    aql_error_number(aql_places[place].line);
    AQL_ERROR(aql_text_column);
    aql_error_number(aql_places[place].column);
    aql_error_bytes((const unsigned char *)"\n", 1);
}

static _Noreturn void aql_fail_bytes(const char *code, const unsigned char *message, size_t length, int place)
{
    aql_fail_header(code, place);
    aql_error_bytes(message, length);
    aql_stop();
}

#define AQL_FAIL(code, message, place) aql_fail_bytes(code, message, sizeof message, place)

/* Checked integers */

#if defined(__GNUC__) && !defined(AQL_PORTABLE)
#define AQL_ADD_OVERFLOWS(a, b, result) __builtin_add_overflow(a, b, result)
#define AQL_SUB_OVERFLOWS(a, b, result) __builtin_sub_overflow(a, b, result)
#define AQL_MUL_OVERFLOWS(a, b, result) __builtin_mul_overflow(a, b, result)
#else
static bool aql_add_overflows(int64_t a, int64_t b, int64_t *result)
{
    if (b > 0 ? a > INT64_MAX - b : a < INT64_MIN - b) {
        return true;
    }
    *result = a + b;
    return false;
}

static bool aql_sub_overflows(int64_t a, int64_t b, int64_t *result)
{
    if (b < 0 ? a > INT64_MAX + b : a < INT64_MIN + b) {
        return true;
    }
    *result = a - b;
    return false;
}

static bool aql_mul_overflows(int64_t a, int64_t b, int64_t *result)
{
    if (a != 0 && b != 0) {
        if (a > 0 ? (b > 0 ? a > INT64_MAX / b : b < INT64_MIN / a)
                  : (b > 0 ? a < INT64_MIN / b : b < INT64_MAX / a)) {
            return true;
        }
    }
    *result = a * b;
    return false;
}
#define AQL_ADD_OVERFLOWS(a, b, result) aql_add_overflows(a, b, result)
#define AQL_SUB_OVERFLOWS(a, b, result) aql_sub_overflows(a, b, result)
#define AQL_MUL_OVERFLOWS(a, b, result) aql_mul_overflows(a, b, result)
#endif

static inline int64_t aql_add(int64_t a, int64_t b, int place)
{
    int64_t result = 0;
    if (AQL_ADD_OVERFLOWS(a, b, &result)) {
        AQL_FAIL("R1001", aql_text_overflow, place);
    }
    return result;
}

static inline int64_t aql_subtract(int64_t a, int64_t b, int place)
{
    int64_t result = 0;
    if (AQL_SUB_OVERFLOWS(a, b, &result)) {
        AQL_FAIL("R1001", aql_text_overflow, place);
    }
    return result;
}

static inline int64_t aql_multiply(int64_t a, int64_t b, int place)
{
    int64_t result = 0;
    if (AQL_MUL_OVERFLOWS(a, b, &result)) {
        AQL_FAIL("R1001", aql_text_overflow, place);
    }
    return result;
}

static inline int64_t aql_remainder(int64_t a, int64_t b, int place)
{
    if (b == 0) {
        AQL_FAIL("R1002", aql_text_zero, place);
    }
    /* INT64_MIN % -1 overflows in C although the answer is zero. */
    return b == -1 ? 0 : a % b;
}

static inline int64_t aql_negate(int64_t a, int place)
{
    return aql_subtract(0, a, place);
}

/* Decimals. Results are always finite, so no program ever sees infinity or
 * a value that differs from itself. */

static inline double aql_finite(double value, int place)
{
    if (!isfinite(value)) {
        AQL_FAIL("R1003", aql_text_too_large, place);
    }
    return value;
}

static inline double aql_add_decimal(double a, double b, int place)
{
    return aql_finite(a + b, place);
}

static inline double aql_subtract_decimal(double a, double b, int place)
{
    return aql_finite(a - b, place);
}

static inline double aql_multiply_decimal(double a, double b, int place)
{
    return aql_finite(a * b, place);
}

static inline double aql_divide(double a, double b, int place)
{
    if (b == 0) {
        AQL_FAIL("R1002", aql_text_zero, place);
    }
    return aql_finite(a / b, place);
}

static inline double aql_remainder_decimal(double a, double b, int place)
{
    if (b == 0) {
        AQL_FAIL("R1002", aql_text_zero, place);
    }
    return fmod(a, b);
}

/* Loops */

static inline int64_t aql_repeat_count(int64_t count, int place)
{
    if (count < 0) {
        AQL_FAIL("R1004", aql_text_negative_count, place);
    }
    return count;
}

static inline int64_t aql_step(int64_t step, int place)
{
    if (step == 0) {
        AQL_FAIL("R1005", aql_text_zero_step, place);
    }
    return step;
}

/* Moves a counter that has not passed `last`. False when the loop is over.
 * The distance is unsigned, so the limits of int64_t are safe. */
static inline bool aql_next(int64_t *counter, int64_t last, int64_t step)
{
    if (step > 0) {
        if ((uint64_t)last - (uint64_t)*counter < (uint64_t)step) {
            return false;
        }
    } else if ((uint64_t)*counter - (uint64_t)last < 0 - (uint64_t)step) {
        return false;
    }
    *counter += step;
    return true;
}

/* Calls. A function that may recurse checks the stack left before it runs. */

static uintptr_t aql_stack_limit = 0;
enum { AQL_STACK_RESERVE = 0x20000 };

static void aql_find_stack_limit(void)
{
#if defined(_WIN32)
    ULONG_PTR low = 0;
    ULONG_PTR high = 0;
    GetCurrentThreadStackLimits(&low, &high);
    aql_stack_limit = (uintptr_t)low + AQL_STACK_RESERVE;
#else
    volatile char here = 0;
    struct rlimit limit;
    uintptr_t size = 0x800000;
#if defined(__linux__)
    /* The stack of the first thread grows up to this limit, so raising it here
     * is enough. Programs on Windows get the same 64 MB from the linker. */
    const rlim_t wanted = 0x4000000;
    if (getrlimit(RLIMIT_STACK, &limit) == 0 && limit.rlim_cur < wanted) {
        limit.rlim_cur = limit.rlim_max < wanted ? limit.rlim_max : wanted;
        (void)setrlimit(RLIMIT_STACK, &limit);
    }
#endif
    if (getrlimit(RLIMIT_STACK, &limit) == 0 && limit.rlim_cur != RLIM_INFINITY) {
        size = (uintptr_t)limit.rlim_cur;
    }
    uintptr_t top = (uintptr_t)&here;
    size -= size / 8;
    aql_stack_limit = size < top ? top - size + AQL_STACK_RESERVE : 0;
#endif
}

static inline void aql_enter(int place)
{
#if defined(__GNUC__)
    uintptr_t here = (uintptr_t)__builtin_frame_address(0);
#else
    volatile char local = 0;
    uintptr_t here = (uintptr_t)&local;
#endif
    if (here < aql_stack_limit) {
        AQL_FAIL("R1006", aql_text_too_deep, place);
    }
}

static _Noreturn void aql_unreachable(void)
{
    abort();
}

/* Memory. Values that share memory count their users. */

static size_t aql_live_blocks = 0;
static size_t aql_copied_lists = 0;
static size_t aql_copied_elements = 0;

static void *aql_resize(void *block, size_t size)
{
    void *result = realloc(block, size);
    if (result == NULL) {
        aql_try_flush();
        AQL_ERROR(aql_text_no_memory);
        aql_stop();
    }
    if (block == NULL) {
        aql_live_blocks++;
    }
    return result;
}

static void aql_free(void *block)
{
    aql_live_blocks--;
    free(block);
}

static void aql_finish(void)
{
    aql_flush();
    (void)aql_live_blocks;
    (void)aql_copied_lists;
    (void)aql_copied_elements;
#if defined(AQL_COUNT_MEMORY)
    fprintf(stderr, "copied lists: %u, elements: %u\n", (unsigned)aql_copied_lists, (unsigned)aql_copied_elements);
    /* Tests only: every block must have been freed. */
    if (aql_live_blocks != 0) {
        fprintf(stderr, "leaked blocks: %u\n", (unsigned)aql_live_blocks);
        exit(3);
    }
#endif
}

/* Text: UTF-8 bytes that never change. `users` is 0 for a text of the program
 * itself, which is never freed. */

typedef struct {
    size_t users;
    size_t length;
    const unsigned char *data;
} aql_text_object;

typedef aql_text_object *aql_text;

static const aql_text_object aql_empty_text = {0, 0, (const unsigned char *)""};

static inline aql_text aql_retain_text(aql_text text)
{
    if (text->users != 0) {
        text->users++;
    }
    return text;
}

static inline void aql_release_text(aql_text text)
{
    if (text->users != 0 && --text->users == 0) {
        aql_free(text);
    }
}

static inline bool aql_same_text(aql_text a, aql_text b)
{
    return a == b || (a->length == b->length && memcmp(a->data, b->data, a->length) == 0);
}

static int64_t aql_text_length(aql_text text)
{
    int64_t count = 0;
    for (size_t index = 0; index < text->length; index++) {
        count += (text->data[index] & 0xC0) != 0x80;
    }
    return count;
}

/* Builds a text. The object and its bytes share one block. */
typedef struct {
    unsigned char *block;
    size_t length;
    size_t capacity;
} aql_builder;

static void aql_add_bytes(aql_builder *builder, const unsigned char *data, size_t length)
{
    if (length == 0) {
        return;
    }
    if (length > builder->capacity - builder->length) {
        size_t needed = builder->length + length;
        builder->capacity = needed > 2 * builder->capacity ? needed : 2 * builder->capacity;
        builder->block = aql_resize(builder->block, sizeof(aql_text_object) + builder->capacity);
    }
    memcpy(builder->block + sizeof(aql_text_object) + builder->length, data, length);
    builder->length += length;
}

static aql_text aql_built_text(aql_builder *builder)
{
    if (builder->block == NULL) {
        return (aql_text)&aql_empty_text;
    }
    aql_text text = (aql_text)(void *)builder->block;
    text->users = 1;
    text->length = builder->length;
    text->data = builder->block + sizeof(aql_text_object);
    return text;
}

/* The other types */

typedef uint32_t aql_character;

enum { AQL_CHOICE_INTEGER, AQL_CHOICE_DECIMAL, AQL_CHOICE_TEXT };

typedef struct {
    int kind;
    union {
        int64_t integer;
        double decimal;
        aql_text text;
    } as;
} aql_choice;

static inline aql_choice aql_choose_integer(int64_t value)
{
    aql_choice choice = {0};
    choice.kind = AQL_CHOICE_INTEGER;
    choice.as.integer = value;
    return choice;
}

static inline aql_choice aql_choose_decimal(double value)
{
    aql_choice choice = {0};
    choice.kind = AQL_CHOICE_DECIMAL;
    choice.as.decimal = value;
    return choice;
}

/* Takes over the caller's use of `value`. */
static inline aql_choice aql_choose_text(aql_text value)
{
    aql_choice choice = {0};
    choice.kind = AQL_CHOICE_TEXT;
    choice.as.text = value;
    return choice;
}

static inline aql_choice aql_retain_choice(aql_choice value)
{
    if (value.kind == AQL_CHOICE_TEXT) {
        aql_retain_text(value.as.text);
    }
    return value;
}

static inline void aql_release_choice(aql_choice value)
{
    if (value.kind == AQL_CHOICE_TEXT) {
        aql_release_text(value.as.text);
    }
}

/* Types without shared memory have nothing to count. */
#define AQL_UNCOUNTED(name, type)                       \
    static inline type aql_retain_##name(type value)    \
    {                                                   \
        return value;                                   \
    }                                                   \
    static inline void aql_release_##name(type value)   \
    {                                                   \
        (void)value;                                    \
    }

AQL_UNCOUNTED(integer, int64_t)
AQL_UNCOUNTED(decimal, double)
AQL_UNCOUNTED(boolean, bool)
AQL_UNCOUNTED(character, aql_character)

/* A value that may be absent. All bytes are zero when it is. */
#define AQL_MAYBE(name, type)                                                      \
    typedef struct {                                                               \
        bool present;                                                              \
        type value;                                                                \
    } aql_maybe_##name;                                                            \
    static inline aql_maybe_##name aql_retain_maybe_##name(aql_maybe_##name maybe) \
    {                                                                              \
        if (maybe.present) {                                                       \
            aql_retain_##name(maybe.value);                                        \
        }                                                                          \
        return maybe;                                                              \
    }                                                                              \
    static inline void aql_release_maybe_##name(aql_maybe_##name maybe)            \
    {                                                                              \
        if (maybe.present) {                                                       \
            aql_release_##name(maybe.value);                                       \
        }                                                                          \
    }

AQL_MAYBE(integer, int64_t)
AQL_MAYBE(decimal, double)
AQL_MAYBE(boolean, bool)
AQL_MAYBE(character, aql_character)
AQL_MAYBE(text, aql_text)
AQL_MAYBE(choice, aql_choice)

/* Values as text. Each `aql_show_*` writes to `out` and returns the length. */

enum { AQL_SHOWN = 48 };

static size_t aql_show_integer(int64_t value, unsigned char *out)
{
    unsigned char digits[20];
    size_t start = sizeof digits;
    uint64_t rest = value < 0 ? 0 - (uint64_t)value : (uint64_t)value;
    do {
        digits[--start] = (unsigned char)('0' + rest % 10);
        rest /= 10;
    } while (rest > 0);
    size_t sign = 0;
    if (value < 0) {
        out[sign++] = '-';
    }
    memcpy(out + sign, digits + start, sizeof digits - start);
    return sign + sizeof digits - start;
}

/* Finds the shortest decimal that reads back as `value`, as "d.ddde+xx". */
static void aql_shortest(double value, char *out, size_t size)
{
    for (int precision = 0; precision < 17; precision++) {
        snprintf(out, size, "%.*e", precision, value);
        if (strtod(out, NULL) == value) {
            return;
        }
        /* Just above a power of two, the next number away from zero can read
         * back even when the nearest one does not. */
        char next[40];
        memcpy(next, out, sizeof next);
        char *digit = strchr(next, 'e') - 1;
        while (digit >= next && (*digit == '9' || *digit < '0')) {
            if (*digit == '9') {
                *digit = '0';
            }
            digit--;
        }
        if (digit >= next) {
            ++*digit;
            if (strtod(next, NULL) == value) {
                memcpy(out, next, sizeof next);
                return;
            }
        }
    }
}

/* The shortest digits that read back as the same value. Whole values keep
 * ".0", so a decimal never looks like an integer. */
static size_t aql_show_decimal(double value, unsigned char *out)
{
    char scientific[40];
    aql_shortest(value, scientific, sizeof scientific);

    /* Split into digits and exponent, because C libraries write the exponent
     * with different widths. */
    char digits[20];
    int count = 0;
    char *at = scientific;
    unsigned char *write = out;
    if (*at == '-') {
        *write++ = '-';
        at++;
    }
    for (; *at != 'e'; at++) {
        if (*at >= '0' && *at <= '9') {
            digits[count++] = *at;
        }
    }
    int exponent = atoi(at + 1);
    while (count > 1 && digits[count - 1] == '0') {
        count--;
    }
    if (exponent < -4 || exponent >= 16) {
        *write++ = (unsigned char)digits[0];
        if (count > 1) {
            *write++ = '.';
            memcpy(write, digits + 1, (size_t)(count - 1));
            write += count - 1;
        }
        char power[8];
        int length = snprintf(power, sizeof power, "e%+03d", exponent);
        memcpy(write, power, (size_t)length);
        return (size_t)(write + length - out);
    }
    if (exponent < 0) {
        *write++ = '0';
        *write++ = '.';
        for (int zero = -1; zero > exponent; zero--) {
            *write++ = '0';
        }
        memcpy(write, digits, (size_t)count);
        return (size_t)(write + count - out);
    }
    for (int place = 0; place <= exponent || place < count; place++) {
        if (place == exponent + 1) {
            *write++ = '.';
        }
        *write++ = place < count ? (unsigned char)digits[place] : '0';
    }
    if (count <= exponent + 1) {
        *write++ = '.';
        *write++ = '0';
    }
    return (size_t)(write - out);
}

static size_t aql_show_character(aql_character value, unsigned char *out)
{
    if (value < 0x80) {
        out[0] = (unsigned char)value;
        return 1;
    }
    size_t length = value < 0x800 ? 2 : value < 0x10000 ? 3 : 4;
    for (size_t index = length - 1; index > 0; index--) {
        out[index] = (unsigned char)(0x80 | (value & 0x3F));
        value >>= 6;
    }
    out[0] = (unsigned char)((0xF00 >> length) | value);
    return length;
}

/* Output (builder is NULL) or a text being built. */
static void aql_send(aql_builder *builder, const unsigned char *data, size_t length)
{
    if (builder == NULL) {
        aql_put(data, length);
    } else {
        aql_add_bytes(builder, data, length);
    }
}

static void aql_send_integer(aql_builder *builder, int64_t value)
{
    unsigned char shown[AQL_SHOWN];
    aql_send(builder, shown, aql_show_integer(value, shown));
}

static void aql_send_decimal(aql_builder *builder, double value)
{
    unsigned char shown[AQL_SHOWN];
    aql_send(builder, shown, aql_show_decimal(value, shown));
}

static void aql_send_boolean(aql_builder *builder, bool value)
{
    if (value) {
        aql_send(builder, aql_text_true, sizeof aql_text_true);
    } else {
        aql_send(builder, aql_text_false, sizeof aql_text_false);
    }
}

static void aql_send_character(aql_builder *builder, aql_character value)
{
    unsigned char shown[AQL_SHOWN];
    aql_send(builder, shown, aql_show_character(value, shown));
}

static void aql_send_text(aql_builder *builder, aql_text value)
{
    aql_send(builder, value->data, value->length);
}

static void aql_send_choice(aql_builder *builder, aql_choice value)
{
    switch (value.kind) {
    case AQL_CHOICE_INTEGER:
        aql_send_integer(builder, value.as.integer);
        break;
    case AQL_CHOICE_DECIMAL:
        aql_send_decimal(builder, value.as.decimal);
        break;
    default:
        aql_send_text(builder, value.as.text);
    }
}

/* Values inside a list. Texts and characters are shown as they are written in
 * a program, so where each one ends is clear. */

static void aql_send_quoted(aql_builder *builder, const unsigned char *data, size_t length, unsigned char quote)
{
    aql_send(builder, &quote, 1);
    size_t start = 0;
    for (size_t index = 0; index < length; index++) {
        unsigned char byte = data[index];
        if (byte != quote && byte != '\\' && byte != '\n') {
            continue;
        }
        unsigned char escaped[2] = {'\\', byte == '\n' ? 'n' : byte};
        aql_send(builder, data + start, index - start);
        aql_send(builder, escaped, 2);
        start = index + 1;
    }
    aql_send(builder, data + start, length - start);
    aql_send(builder, &quote, 1);
}

#define aql_send_item_integer aql_send_integer
#define aql_send_item_decimal aql_send_decimal
#define aql_send_item_boolean aql_send_boolean

static void aql_send_item_character(aql_builder *builder, aql_character value)
{
    unsigned char shown[AQL_SHOWN];
    aql_send_quoted(builder, shown, aql_show_character(value, shown), '\'');
}

static void aql_send_item_text(aql_builder *builder, aql_text value)
{
    aql_send_quoted(builder, value->data, value->length, '"');
}

static void aql_send_item_choice(aql_builder *builder, aql_choice value)
{
    if (value.kind == AQL_CHOICE_TEXT) {
        aql_send_item_text(builder, value.as.text);
    } else {
        aql_send_choice(builder, value);
    }
}

#define AQL_MAYBE_ITEM(name)                                                                \
    static inline void aql_send_item_maybe_##name(aql_builder *builder, aql_maybe_##name maybe) \
    {                                                                                       \
        if (maybe.present) {                                                                \
            aql_send_item_##name(builder, maybe.value);                                     \
        } else {                                                                            \
            aql_send(builder, aql_text_nothing, sizeof aql_text_nothing);                   \
        }                                                                                   \
    }

AQL_MAYBE_ITEM(integer)
AQL_MAYBE_ITEM(decimal)
AQL_MAYBE_ITEM(boolean)
AQL_MAYBE_ITEM(character)
AQL_MAYBE_ITEM(text)
AQL_MAYBE_ITEM(choice)

/* Lists. Assigning a list shares it. It is copied when it is changed while it
 * has other users. `users` is 0 for the empty list, which is never freed or
 * changed. */

static _Noreturn void aql_fail_index(int64_t index, size_t length, int place)
{
    aql_fail_header("R2001", place);
    AQL_ERROR(aql_text_no_item);
    aql_error_number(index);
    AQL_ERROR(aql_text_list_length);
    aql_error_number((int64_t)length);
    AQL_ERROR(aql_text_index_rule);
    aql_stop();
}

/* `at` is where the object is made. */
static _Noreturn void aql_fail_not_stored(const aql_text_object *name, int at)
{
    aql_fail_header("R4001", at);
    AQL_ERROR(aql_text_not_stored);
    aql_error_bytes(name->data, name->length);
    AQL_ERROR(aql_text_store_rule);
    aql_stop();
}

static inline void aql_need_stored(bool stored, int place)
{
    if (!stored) {
        aql_fail_header("R4002", place);
        AQL_ERROR(aql_text_too_early);
        aql_stop();
    }
}

static inline void aql_check_index(int64_t index, size_t length, int place)
{
    /* A negative index becomes larger than any length. */
    if ((uint64_t)index >= length) {
        aql_fail_index(index, length, place);
    }
}

static inline void aql_send_separator(aql_builder *builder)
{
    aql_send(builder, aql_text_separator, sizeof aql_text_separator);
}

/* Defines the list whose elements have the C type `type`. */
#define AQL_LIST(name, type)                                                                  \
    typedef struct {                                                                          \
        size_t users;                                                                         \
        size_t length;                                                                        \
        type items[];                                                                         \
    } aql_object_list_##name;                                                                 \
    typedef aql_object_list_##name *aql_list_##name;                                          \
    static const aql_object_list_##name aql_empty_list_##name = {0};                          \
    /* The caller fills every element. */                                                     \
    static inline aql_list_##name aql_new_list_##name(size_t length)                          \
    {                                                                                         \
        if (length == 0) {                                                                    \
            return (aql_list_##name)&aql_empty_list_##name;                                   \
        }                                                                                     \
        aql_list_##name list = aql_resize(NULL, sizeof *list + length * sizeof(type));        \
        list->users = 1;                                                                      \
        list->length = length;                                                                \
        return list;                                                                          \
    }                                                                                         \
    static inline aql_list_##name aql_retain_list_##name(aql_list_##name list)                \
    {                                                                                         \
        if (list->users != 0) {                                                               \
            list->users++;                                                                    \
        }                                                                                     \
        return list;                                                                          \
    }                                                                                         \
    static inline void aql_release_list_##name(aql_list_##name list)                          \
    {                                                                                         \
        if (list->users != 0 && --list->users == 0) {                                         \
            for (size_t index = 0; index < list->length; index++) {                           \
                aql_release_##name(list->items[index]);                                       \
            }                                                                                 \
            aql_free(list);                                                                   \
        }                                                                                     \
    }                                                                                         \
    static inline type aql_get_list_##name(aql_list_##name list, int64_t index, int place)    \
    {                                                                                         \
        aql_check_index(index, list->length, place);                                          \
        return list->items[index];                                                            \
    }                                                                                         \
    /* An element that only `*list` can see, ready to be changed. */                          \
    static inline type *aql_own_list_##name(aql_list_##name *list, int64_t index, int place)  \
    {                                                                                         \
        aql_list_##name old = *list;                                                          \
        aql_check_index(index, old->length, place);                                           \
        if (old->users != 1) {                                                                \
            aql_list_##name copy = aql_new_list_##name(old->length);                          \
            for (size_t item = 0; item < old->length; item++) {                               \
                copy->items[item] = aql_retain_##name(old->items[item]);                      \
            }                                                                                 \
            aql_copied_lists++;                                                               \
            aql_copied_elements += old->length;                                               \
            aql_release_list_##name(old);                                                     \
            *list = copy;                                                                     \
        }                                                                                     \
        return &(*list)->items[index];                                                        \
    }                                                                                         \
    static inline void aql_send_list_##name(aql_builder *builder, aql_list_##name list)       \
    {                                                                                         \
        aql_send(builder, (const unsigned char *)"[", 1);                                     \
        for (size_t index = 0; index < list->length; index++) {                               \
            if (index > 0) {                                                                  \
                aql_send_separator(builder);                                                  \
            }                                                                                 \
            aql_send_item_##name(builder, list->items[index]);                                \
        }                                                                                     \
        aql_send(builder, (const unsigned char *)"]", 1);                                     \
    }                                                                                         \
    static inline void aql_send_item_list_##name(aql_builder *builder, aql_list_##name list)  \
    {                                                                                         \
        aql_send_list_##name(builder, list);                                                  \
    }

static void aql_space(void)
{
    aql_put((const unsigned char *)" ", 1);
}

/* Recoverable failures. Each `aql_read_*` and `aql_to_*` returns one of these
 * and sets its result only for AQL_OK. */

enum {
    AQL_OK,
    AQL_NOT_INTEGER,
    AQL_NOT_DECIMAL,
    AQL_NOT_BOOLEAN,
    AQL_NOT_CHARACTER,
    AQL_OUT_OF_RANGE,
    AQL_END_OF_INPUT,
    AQL_NOT_UTF8
};

/* The start of the text that caused the last failure, for its message. */
static unsigned char aql_culprit[640];
static size_t aql_culprit_length = 0;
enum { AQL_CULPRIT_CHARACTERS = 40 };

static aql_character aql_next_character(const unsigned char **at)
{
    const unsigned char *data = *at;
    int more = data[0] < 0x80 ? 0 : data[0] < 0xE0 ? 1 : data[0] < 0xF0 ? 2 : 3;
    aql_character value = more == 0 ? data[0] : (aql_character)(data[0] & (0x3F >> more));
    for (int index = 1; index <= more; index++) {
        value = (value << 6) | (data[index] & 0x3F);
    }
    *at = data + more + 1;
    return value;
}

static int aql_fail_with(int failure, const unsigned char *data, size_t length)
{
    const unsigned char *end = data + length;
    aql_culprit_length = 0;
    for (int count = 0; data < end; count++) {
        if (count == AQL_CULPRIT_CHARACTERS) {
            memcpy(aql_culprit + aql_culprit_length, "...", 3);
            aql_culprit_length += 3;
            break;
        }
        aql_character value = aql_next_character(&data);
        /* Control and direction characters would disturb the message. */
        bool hidden = value < 0x20 || (value >= 0x7F && value < 0xA0) || value == 0x61C || value == 0x200E
            || value == 0x200F || (value >= 0x202A && value <= 0x202E) || (value >= 0x2066 && value <= 0x2069);
        unsigned char *out = aql_culprit + aql_culprit_length;
        if (hidden) {
            char escaped[8];
            snprintf(escaped, sizeof escaped, "\\u%04X", (unsigned)(value & 0xFFFF));
            memcpy(out, escaped, 6);
            aql_culprit_length += 6;
        } else {
            aql_culprit_length += aql_show_character(value, out);
        }
    }
    return failure;
}

/* Stops the program for a failure that no fallback handles. */
static _Noreturn void aql_unhandled(int failure, int place)
{
    const char *code = failure == AQL_OUT_OF_RANGE ? "R3002"
        : failure == AQL_END_OF_INPUT              ? "R3003"
        : failure == AQL_NOT_UTF8                  ? "R3004"
                                                   : "R3001";
    aql_fail_header(code, place);
    if (failure == AQL_END_OF_INPUT) {
        AQL_ERROR(aql_text_end_of_input);
    } else if (failure == AQL_NOT_UTF8) {
        AQL_ERROR(aql_text_not_utf8);
    } else {
        AQL_ERROR(aql_text_open_quote);
        aql_error_bytes(aql_culprit, aql_culprit_length);
        AQL_ERROR(aql_text_close_quote);
        switch (failure) {
        case AQL_NOT_INTEGER:
            AQL_ERROR(aql_text_not_integer);
            break;
        case AQL_NOT_DECIMAL:
            AQL_ERROR(aql_text_not_decimal);
            break;
        case AQL_NOT_BOOLEAN:
            AQL_ERROR(aql_text_not_boolean);
            break;
        case AQL_NOT_CHARACTER:
            AQL_ERROR(aql_text_not_character);
            break;
        default:
            AQL_ERROR(aql_text_out_of_range);
        }
    }
    AQL_ERROR(aql_text_use_fallback);
    aql_stop();
}

/* Text to numbers. Spaces around the number are ignored. */

typedef struct {
    const unsigned char *at;
    const unsigned char *end;
} aql_scanner;

static aql_scanner aql_scan(aql_text text)
{
    aql_scanner scanner = {text->data, text->data + text->length};
    while (scanner.at < scanner.end && (*scanner.at == ' ' || *scanner.at == '\t')) {
        scanner.at++;
    }
    while (scanner.at < scanner.end && (scanner.end[-1] == ' ' || scanner.end[-1] == '\t')) {
        scanner.end--;
    }
    return scanner;
}

/* The next digit of either digit set, or -1. */
static int aql_scan_digit(aql_scanner *scanner)
{
    const unsigned char *at = scanner->at;
    if (at < scanner->end && at[0] >= '0' && at[0] <= '9') {
        scanner->at++;
        return at[0] - '0';
    }
    if (scanner->end - at >= 2 && at[0] == 0xD9 && at[1] >= 0xA0 && at[1] <= 0xA9) {
        scanner->at += 2;
        return at[1] - 0xA0;
    }
    return -1;
}

static bool aql_scan_byte(aql_scanner *scanner, unsigned char byte)
{
    if (scanner->at < scanner->end && *scanner->at == byte) {
        scanner->at++;
        return true;
    }
    return false;
}

static int aql_parse_integer(aql_text text, int64_t *result)
{
    aql_scanner scanner = aql_scan(text);
    bool negative = aql_scan_byte(&scanner, '-');
    if (!negative) {
        aql_scan_byte(&scanner, '+');
    }
    /* Collected as a negative number, whose range is one larger. */
    int64_t value = 0;
    bool fits = true;
    bool any = false;
    for (int digit; (digit = aql_scan_digit(&scanner)) >= 0; any = true) {
        if (value < INT64_MIN / 10 || value * 10 < INT64_MIN + digit) {
            fits = false;
            value = 0;
        }
        value = value * 10 - digit;
    }
    if (!any || scanner.at != scanner.end) {
        return aql_fail_with(AQL_NOT_INTEGER, text->data, text->length);
    }
    if (!fits || (!negative && value == INT64_MIN)) {
        return aql_fail_with(AQL_OUT_OF_RANGE, text->data, text->length);
    }
    *result = negative ? value : -value;
    return AQL_OK;
}

static int aql_parse_decimal(aql_text text, double *result)
{
    aql_scanner scanner = aql_scan(text);
    char small[128];
    size_t room = text->length + 2;
    char *digits = room <= sizeof small ? small : aql_resize(NULL, room);
    size_t count = 0;
    if (aql_scan_byte(&scanner, '-')) {
        digits[count++] = '-';
    } else {
        aql_scan_byte(&scanner, '+');
    }
    size_t start = count;
    for (int digit; (digit = aql_scan_digit(&scanner)) >= 0;) {
        digits[count++] = (char)('0' + digit);
    }
    bool valid = count > start;
    if (valid && aql_scan_byte(&scanner, '.')) {
        digits[count++] = '.';
        start = count;
        for (int digit; (digit = aql_scan_digit(&scanner)) >= 0;) {
            digits[count++] = (char)('0' + digit);
        }
        valid = count > start;
    }
    valid = valid && scanner.at == scanner.end;
    digits[count] = '\0';
    double value = valid ? strtod(digits, NULL) : 0;
    if (digits != small) {
        aql_free(digits);
    }
    if (!valid) {
        return aql_fail_with(AQL_NOT_DECIMAL, text->data, text->length);
    }
    if (!isfinite(value)) {
        return aql_fail_with(AQL_OUT_OF_RANGE, text->data, text->length);
    }
    *result = value;
    return AQL_OK;
}

static int aql_parse_boolean(aql_text text, bool *result)
{
    aql_scanner scanner = aql_scan(text);
    size_t length = (size_t)(scanner.end - scanner.at);
    if (length == sizeof aql_text_true && memcmp(scanner.at, aql_text_true, length) == 0) {
        *result = true;
        return AQL_OK;
    }
    if (length == sizeof aql_text_false && memcmp(scanner.at, aql_text_false, length) == 0) {
        *result = false;
        return AQL_OK;
    }
    return aql_fail_with(AQL_NOT_BOOLEAN, text->data, text->length);
}

static int aql_parse_character(aql_text text, aql_character *result)
{
    if (aql_text_length(text) != 1) {
        return aql_fail_with(AQL_NOT_CHARACTER, text->data, text->length);
    }
    const unsigned char *at = text->data;
    *result = aql_next_character(&at);
    return AQL_OK;
}

/* Drops the fraction. */
static int aql_decimal_to_integer(double value, int64_t *result)
{
    if (!(value >= -9223372036854775808.0 && value < 9223372036854775808.0)) {
        unsigned char shown[AQL_SHOWN];
        return aql_fail_with(AQL_OUT_OF_RANGE, shown, aql_show_decimal(value, shown));
    }
    *result = (int64_t)value;
    return AQL_OK;
}

static int aql_choice_to_integer(aql_choice value, int64_t *result)
{
    switch (value.kind) {
    case AQL_CHOICE_INTEGER:
        *result = value.as.integer;
        return AQL_OK;
    case AQL_CHOICE_DECIMAL:
        return aql_decimal_to_integer(value.as.decimal, result);
    default:
        return aql_parse_integer(value.as.text, result);
    }
}

static int aql_choice_to_decimal(aql_choice value, double *result)
{
    switch (value.kind) {
    case AQL_CHOICE_INTEGER:
        *result = (double)value.as.integer;
        return AQL_OK;
    case AQL_CHOICE_DECIMAL:
        *result = value.as.decimal;
        return AQL_OK;
    default:
        return aql_parse_decimal(value.as.text, result);
    }
}

/* Input */

static unsigned char aql_input[65536];
static size_t aql_input_at = 0;
static size_t aql_input_end = 0;
static bool aql_input_started = false;

/* Fills aql_input and returns false at the end of the input. */
static bool aql_read_more(void)
{
    aql_input_at = 0;
    aql_input_end = 0;
#if defined(_WIN32)
    HANDLE handle = GetStdHandle(STD_INPUT_HANDLE);
    if (handle == NULL || handle == INVALID_HANDLE_VALUE) {
        return false;
    }
    DWORD mode;
    if (GetConsoleMode(handle, &mode)) {
        /* A console gives UTF-16. One pair can arrive in two parts. */
        static WCHAR wide[8192];
        static DWORD kept = 0;
        DWORD count = 0;
        if (!ReadConsoleW(handle, wide + kept, 8191 - kept, &count, NULL) || count == 0) {
            return false;
        }
        /* Ctrl+Z at the start of a line ends the input. */
        if (kept == 0 && wide[0] == 0x1A) {
            return false;
        }
        count += kept;
        kept = count > 1 && wide[count - 1] >= 0xD800 && wide[count - 1] < 0xDC00 ? 1 : 0;
        int size = WideCharToMultiByte(CP_UTF8, 0, wide, (int)(count - kept), (char *)aql_input,
                                       (int)sizeof aql_input, NULL, NULL);
        if (kept == 1) {
            wide[0] = wide[count - 1];
        }
        aql_input_end = size > 0 ? (size_t)size : 0;
        return aql_input_end > 0;
    }
    DWORD count = 0;
    if (!ReadFile(handle, aql_input, sizeof aql_input, &count, NULL)) {
        return false;
    }
    aql_input_end = count;
#else
    ssize_t count;
    do {
        count = read(0, aql_input, sizeof aql_input);
    } while (count < 0 && errno == EINTR);
    if (count <= 0) {
        return false;
    }
    aql_input_end = (size_t)count;
#endif
    return aql_input_end > 0;
}

static bool aql_is_utf8(const unsigned char *at, size_t length)
{
    const unsigned char *end = at + length;
    while (at < end) {
        unsigned char first = *at++;
        if (first < 0x80) {
            continue;
        }
        int more = first >= 0xC2 && first < 0xE0 ? 1 : first >= 0xE0 && first < 0xF0 ? 2 : first >= 0xF0 && first < 0xF5 ? 3 : 0;
        if (more == 0 || end - at < more) {
            return false;
        }
        /* The second byte excludes long forms, surrogates and large values. */
        unsigned char low = first == 0xE0 ? 0xA0 : first == 0xF0 ? 0x90 : 0x80;
        unsigned char high = first == 0xED ? 0x9F : first == 0xF4 ? 0x8F : 0xBF;
        if (at[0] < low || at[0] > high) {
            return false;
        }
        for (int index = 1; index < more; index++) {
            if ((at[index] & 0xC0) != 0x80) {
                return false;
            }
        }
        at += more;
    }
    return true;
}

/* Reads one line without its LF or CRLF. `prompt` may be NULL. */
static int aql_read_text(aql_text prompt, aql_text *result)
{
    if (prompt != NULL) {
        aql_send_text(NULL, prompt);
        aql_flush();
    }
    aql_builder builder = {0};
    bool any = false;
    bool ended = false;
    while (!ended) {
        if (aql_input_at == aql_input_end) {
            /* Everything printed so far must be visible while waiting. */
            aql_flush();
            if (!aql_read_more()) {
                break;
            }
        }
        const unsigned char *start = aql_input + aql_input_at;
        const unsigned char *line_end = memchr(start, '\n', aql_input_end - aql_input_at);
        size_t length = line_end == NULL ? aql_input_end - aql_input_at : (size_t)(line_end - start);
        aql_add_bytes(&builder, start, length);
        aql_input_at += length;
        any = true;
        if (line_end != NULL) {
            aql_input_at++;
            ended = true;
        }
    }
    if (!any) {
        return AQL_END_OF_INPUT;
    }
    unsigned char *data = builder.block == NULL ? NULL : builder.block + sizeof(aql_text_object);
    if (ended && builder.length > 0 && data[builder.length - 1] == '\r') {
        builder.length--;
    }
    /* Some tools put a byte order mark at the start of a file or pipe. */
    if (!aql_input_started && builder.length >= 3 && memcmp(data, "\xEF\xBB\xBF", 3) == 0) {
        builder.length -= 3;
        memmove(data, data + 3, builder.length);
    }
    aql_input_started = true;
    if (builder.length > 0 && !aql_is_utf8(data, builder.length)) {
        aql_free(builder.block);
        return AQL_NOT_UTF8;
    }
    *result = aql_built_text(&builder);
    return AQL_OK;
}

static int aql_read_integer(aql_text prompt, int64_t *result)
{
    aql_text line;
    int failure = aql_read_text(prompt, &line);
    if (failure == AQL_OK) {
        failure = aql_parse_integer(line, result);
        aql_release_text(line);
    }
    return failure;
}

static int aql_read_decimal(aql_text prompt, double *result)
{
    aql_text line;
    int failure = aql_read_text(prompt, &line);
    if (failure == AQL_OK) {
        failure = aql_parse_decimal(line, result);
        aql_release_text(line);
    }
    return failure;
}

/* A whole line that is an integer or a decimal becomes that number. An integer
 * that does not fit is a failure, not a less exact decimal. */
static int aql_read_choice(aql_text prompt, aql_choice *result)
{
    aql_text line;
    /* Both are always set before use, but GCC 13 warns that they may not be. */
    int64_t integer = 0;
    double decimal = 0.0;
    int failure = aql_read_text(prompt, &line);
    if (failure != AQL_OK) {
        return failure;
    }
    failure = aql_parse_integer(line, &integer);
    if (failure == AQL_NOT_INTEGER) {
        failure = aql_parse_decimal(line, &decimal);
        if (failure == AQL_NOT_DECIMAL) {
            *result = aql_choose_text(line);
            return AQL_OK;
        }
        if (failure == AQL_OK) {
            *result = aql_choose_decimal(decimal);
        }
    } else if (failure == AQL_OK) {
        *result = aql_choose_integer(integer);
    }
    aql_release_text(line);
    return failure;
}
