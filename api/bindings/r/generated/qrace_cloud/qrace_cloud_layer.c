// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.
//
// Generated from the abi.json of qrace_cloud by qrace-control-bindgen. Do not edit.

// Compiled into an R package. R keeps each argument until the call has returned, and frees what
// `R_alloc` gave then. Any call to R may end this function on an error, without a return: what the
// library gives away is therefore put into an R object made before the call, which frees it.

#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#define R_NO_REMAP
#include <R.h>
#include <Rinternals.h>

#include "qrace_cloud.h"

// The largest whole number up to which a double has every one.
static const double MAX_WHOLE = 9007199254740992.0;

// Gives a value back if it is one value and not several.
static inline SEXP get_only(SEXP value, const char *name) {
    if (Rf_xlength(value) != 1) {
        Rf_error("`%s` must be one value", name);
    }
    return value;
}

// Gives a value back if it is one value, or `NULL` where it may be left out.
static inline SEXP get_only_or_null(SEXP value, const char *name) {
    return Rf_isNull(value) ? value : get_only(value, name);
}

static inline double read_number(SEXP value, R_xlen_t index, const char *name) {
    // A date is a number of R's with a class, and so are others that do not mean the number they hold.
    if (Rf_isObject(value)) {
        Rf_error("`%s` must be a number with no class", name);
    }
    if (Rf_isReal(value) && !R_IsNA(REAL(value)[index])) {
        return REAL(value)[index];
    }
    if (Rf_isInteger(value) && INTEGER(value)[index] != NA_INTEGER) {
        return INTEGER(value)[index];
    }
    Rf_error("`%s` must be a number", name);
}

static inline double read_whole(SEXP value, R_xlen_t index, const char *name, double min, double max) {
    double number = read_number(value, index, name);
    if (!(number >= min && number <= max) || number != (double)(int64_t)number) {
        Rf_error("`%s` must be a whole number from %.0f to %.0f", name, min, max);
    }
    return number;
}

static inline bool read_flag(SEXP value, R_xlen_t index, const char *name) {
    if (!Rf_isLogical(value) || LOGICAL(value)[index] == NA_LOGICAL) {
        Rf_error("`%s` must be TRUE or FALSE", name);
    }
    return LOGICAL(value)[index];
}

static inline const char *read_text(SEXP value, R_xlen_t index, const char *name) {
    if (!Rf_isString(value) || STRING_ELT(value, index) == NA_STRING) {
        Rf_error("`%s` must be a string", name);
    }
    return Rf_translateCharUTF8(STRING_ELT(value, index));
}

static inline const char *read_text_or_null(SEXP value, const char *name) {
    return Rf_isNull(value) ? NULL : read_text(get_only(value, name), 0, name);
}

// The place of a string among those an enum has.
static inline int read_choice(
    SEXP value, R_xlen_t index, const char *name, const char *const *choices, int count) {
    const char *text = read_text(value, index, name);
    for (int choice = 0; choice < count; choice++) {
        if (strcmp(text, choices[choice]) == 0) {
            return choice;
        }
    }
    Rf_error("`%s` cannot be \"%s\"", name, text);
}

// The pointer of a handle, or null for `NULL`: whether it must be given is for the library to say.
static inline void *read_handle(SEXP value, const char *name, const char *type) {
    if (Rf_isNull(value)) {
        return NULL;
    }
    if (TYPEOF(value) != EXTPTRSXP || R_ExternalPtrTag(value) != Rf_install(type)) {
        Rf_error("`%s` must be a handle of the type %s", name, type);
    }
    if (R_ExternalPtrAddr(value) == NULL) {
        Rf_error("`%s` is closed", name);
    }
    return R_ExternalPtrAddr(value);
}

static inline SEXP read_list(SEXP value, const char *name) {
    if (TYPEOF(value) != VECSXP) {
        Rf_error("`%s` must be a list", name);
    }
    return value;
}

// The member of a list by that name, or `NULL`.
static inline SEXP get_member(SEXP list, const char *name) {
    SEXP names = Rf_getAttrib(list, R_NamesSymbol);
    for (R_xlen_t index = 0; index < Rf_xlength(names); index++) {
        if (strcmp(CHAR(STRING_ELT(names, index)), name) == 0) {
            return VECTOR_ELT(list, index);
        }
    }
    return R_NilValue;
}

// Fails if two arrays that go together have not as many values.
static inline void check_count(SEXP array, size_t count, const char *name) {
    if ((size_t)Rf_xlength(array) != count) {
        Rf_error("`%s` must be the count of each array it is of", name);
    }
}

// The length that arrays share, from that of those before one and its own. An empty one is left out, which
// the library sees as null.
static inline size_t share_length(size_t length, SEXP array, const char *name) {
    size_t own_length = (size_t)Rf_xlength(array);
    if (length != 0 && own_length != 0 && own_length != length) {
        Rf_error("the arrays that `%s` counts differ in length: %.0f and %.0f", name, (double)length,
                 (double)own_length);
    }
    return own_length == 0 ? length : own_length;
}

static inline void check_most(SEXP array, size_t most, const char *name) {
    if ((size_t)Rf_xlength(array) > most) {
        Rf_error("`%s` must have at most %.0f values", name, (double)most);
    }
}

// An object of R that frees what is put into it once nothing holds it.
static inline SEXP make_owner(const char *type, R_CFinalizer_t free_content) {
    SEXP owner = PROTECT(R_MakeExternalPtr(NULL, Rf_install(type), R_NilValue));
    R_RegisterCFinalizerEx(owner, free_content, TRUE);
    UNPROTECT(1);
    return owner;
}

static inline double get_exact(double number) {
    if (number > MAX_WHOLE || number < -MAX_WHOLE) {
        Rf_error("the library gave %.0f, which is too large for a number of R to be exact", number);
    }
    return number;
}

static inline SEXP make_string(const char *text) {
    return text == NULL ? NA_STRING : Rf_mkCharCE(text, CE_UTF8);
}

static inline SEXP make_text(const char *text) {
    return text == NULL ? R_NilValue : Rf_ScalarString(make_string(text));
}

// A copy of a text of the library, which the caller frees, or null.
static inline char *copy_text(const char *text) {
    return text == NULL ? NULL : strdup(text);
}

static inline const char *get_QraceCloudStatus_name(QraceCloudStatus variant) {
    switch (variant) {
    case QRACE_CLOUD_OK: return "ok";
    case QRACE_CLOUD_INVALID_INPUT: return "invalid_input";
    case QRACE_CLOUD_UNAUTHENTICATED: return "unauthenticated";
    case QRACE_CLOUD_FORBIDDEN: return "forbidden";
    case QRACE_CLOUD_NOT_FOUND: return "not_found";
    case QRACE_CLOUD_CONFLICT: return "conflict";
    case QRACE_CLOUD_TOO_MANY_REQUESTS: return "too_many_requests";
    case QRACE_CLOUD_UNAVAILABLE: return "unavailable";
    case QRACE_CLOUD_IO_ERROR: return "io_error";
    case QRACE_CLOUD_INTERNAL_ERROR: return "internal_error";
    }
    Rf_error("the library gave %d, which is no QraceCloudStatus: it is of another version", (int)variant);
}


static SEXP make_failure(QraceCloudStatus status) {
    char *message = copy_text(qrace_cloud_last_error_message());
    char *detail = NULL;
    double line = 0;
    double column = 0;
    const char *names[] = {"status", "message", "line", "column", "detail", ""};
    SEXP failure = PROTECT(Rf_mkNamed(VECSXP, names));
    SET_VECTOR_ELT(failure, 0, make_text(get_QraceCloudStatus_name(status)));
    SET_VECTOR_ELT(failure, 1, make_text(message));
    SET_VECTOR_ELT(failure, 2, Rf_ScalarReal(line));
    SET_VECTOR_ELT(failure, 3, Rf_ScalarReal(column));
    SET_VECTOR_ELT(failure, 4, make_text(detail));
    free(message);
    free(detail);
    Rf_setAttrib(failure, R_ClassSymbol, PROTECT(Rf_mkString("qrace_cloud_failure")));
    UNPROTECT(2);
    return failure;
}

static void free_text(SEXP owner) {
    char *content = (char *)R_ExternalPtrAddr(owner);
    R_ClearExternalPtr(owner);
    qrace_cloud_free_string(content);
}

static void free_QraceCloudClient(SEXP owner) {
    QraceCloudClient *content = (QraceCloudClient *)R_ExternalPtrAddr(owner);
    R_ClearExternalPtr(owner);
    qrace_cloud_client_free(content);
}

static SEXP C_qrace_cloud_client_free(SEXP handle) {
    if (TYPEOF(handle) != EXTPTRSXP || R_ExternalPtrTag(handle) != Rf_install("QraceCloudClient")) {
        Rf_error("it must be a handle of the type QraceCloudClient");
    }
    free_QraceCloudClient(handle);
    return R_NilValue;
}

static void free_QraceCloudServer(SEXP owner) {
    QraceCloudServer *content = (QraceCloudServer *)R_ExternalPtrAddr(owner);
    R_ClearExternalPtr(owner);
    qrace_cloud_server_free(content);
}

static SEXP C_qrace_cloud_server_free(SEXP handle) {
    if (TYPEOF(handle) != EXTPTRSXP || R_ExternalPtrTag(handle) != Rf_install("QraceCloudServer")) {
        Rf_error("it must be a handle of the type QraceCloudServer");
    }
    free_QraceCloudServer(handle);
    return R_NilValue;
}

static SEXP C_qrace_cloud_call(SEXP client_value, SEXP operation_value, SEXP arguments_value) {
    QraceCloudClient *client_native = read_handle(client_value, "client", "QraceCloudClient");
    const char *operation_native = read_text_or_null(operation_value, "operation");
    const char *arguments_native = read_text_or_null(arguments_value, "arguments");
    char *answer_native = NULL;
    SEXP answer_owner = PROTECT(make_owner("text", free_text));
    QraceCloudStatus status = qrace_cloud_call(client_native, operation_native, arguments_native, &answer_native);
    R_SetExternalPtrAddr(answer_owner, answer_native);
    if (status != 0) {
        UNPROTECT(1);
        return make_failure(status);
    }
    SEXP result = PROTECT(make_text(answer_native));
    free_text(answer_owner);
    UNPROTECT(2);
    return result;
}

static SEXP C_qrace_cloud_connect(SEXP url_value, SEXP token_value) {
    const char *url_native = read_text_or_null(url_value, "url");
    const char *token_native = read_text_or_null(token_value, "token");
    QraceCloudClient *client_native = NULL;
    SEXP client_owner = PROTECT(make_owner("QraceCloudClient", free_QraceCloudClient));
    QraceCloudStatus status = qrace_cloud_connect(url_native, token_native, &client_native);
    R_SetExternalPtrAddr(client_owner, client_native);
    if (status != 0) {
        UNPROTECT(1);
        return make_failure(status);
    }
    SEXP result = PROTECT(client_owner);
    UNPROTECT(2);
    return result;
}

static SEXP C_qrace_cloud_create_token(SEXP config_value, SEXP email_value, SEXP is_for_everything_value, SEXP days_value) {
    const char *config_native = read_text_or_null(config_value, "config");
    const char *email_native = read_text_or_null(email_value, "email");
    bool is_for_everything_native = read_flag(get_only(is_for_everything_value, "is_for_everything"), 0, "is_for_everything");
    uint32_t days_native = (uint32_t)read_whole(get_only(days_value, "days"), 0, "days", 0, UINT32_MAX);
    char *token_native = NULL;
    SEXP token_owner = PROTECT(make_owner("text", free_text));
    QraceCloudStatus status = qrace_cloud_create_token(config_native, email_native, is_for_everything_native, days_native, &token_native);
    R_SetExternalPtrAddr(token_owner, token_native);
    if (status != 0) {
        UNPROTECT(1);
        return make_failure(status);
    }
    SEXP result = PROTECT(make_text(token_native));
    free_text(token_owner);
    UNPROTECT(2);
    return result;
}

static SEXP C_qrace_cloud_download(SEXP client_value, SEXP operation_value, SEXP arguments_value, SEXP file_value) {
    QraceCloudClient *client_native = read_handle(client_value, "client", "QraceCloudClient");
    const char *operation_native = read_text_or_null(operation_value, "operation");
    const char *arguments_native = read_text_or_null(arguments_value, "arguments");
    const char *file_native = read_text_or_null(file_value, "file");
    QraceCloudStatus status = qrace_cloud_download(client_native, operation_native, arguments_native, file_native);
    if (status != 0) {
        return make_failure(status);
    }
    return R_NilValue;
}

static SEXP C_qrace_cloud_get_version(void) {
    const char *returned = qrace_cloud_get_version();
    return make_text(returned);
}

static SEXP C_qrace_cloud_list_operations(void) {
    char *operations_native = NULL;
    SEXP operations_owner = PROTECT(make_owner("text", free_text));
    QraceCloudStatus status = qrace_cloud_list_operations(&operations_native);
    R_SetExternalPtrAddr(operations_owner, operations_native);
    if (status != 0) {
        UNPROTECT(1);
        return make_failure(status);
    }
    SEXP result = PROTECT(make_text(operations_native));
    free_text(operations_owner);
    UNPROTECT(2);
    return result;
}

static SEXP C_qrace_cloud_server_get_url(SEXP server_value) {
    QraceCloudServer *server_native = read_handle(server_value, "server", "QraceCloudServer");
    const char *url_native = NULL;
    QraceCloudStatus status = qrace_cloud_server_get_url(server_native, &url_native);
    if (status != 0) {
        return make_failure(status);
    }
    SEXP result = PROTECT(make_text(url_native));
    UNPROTECT(1);
    return result;
}

static SEXP C_qrace_cloud_server_start(SEXP config_value) {
    const char *config_native = read_text_or_null(config_value, "config");
    QraceCloudServer *server_native = NULL;
    SEXP server_owner = PROTECT(make_owner("QraceCloudServer", free_QraceCloudServer));
    QraceCloudStatus status = qrace_cloud_server_start(config_native, &server_native);
    R_SetExternalPtrAddr(server_owner, server_native);
    if (status != 0) {
        UNPROTECT(1);
        return make_failure(status);
    }
    SEXP result = PROTECT(server_owner);
    UNPROTECT(2);
    return result;
}

static SEXP C_qrace_cloud_server_stop(SEXP server_value) {
    QraceCloudServer *server_native = read_handle(server_value, "server", "QraceCloudServer");
    QraceCloudStatus status = qrace_cloud_server_stop(server_native);
    if (status != 0) {
        return make_failure(status);
    }
    return R_NilValue;
}

const R_CallMethodDef qrace_cloud_functions[] = {
    {"C_qrace_cloud_client_free", (DL_FUNC)&C_qrace_cloud_client_free, 1},
    {"C_qrace_cloud_server_free", (DL_FUNC)&C_qrace_cloud_server_free, 1},
    {"C_qrace_cloud_call", (DL_FUNC)&C_qrace_cloud_call, 3},
    {"C_qrace_cloud_connect", (DL_FUNC)&C_qrace_cloud_connect, 2},
    {"C_qrace_cloud_create_token", (DL_FUNC)&C_qrace_cloud_create_token, 4},
    {"C_qrace_cloud_download", (DL_FUNC)&C_qrace_cloud_download, 4},
    {"C_qrace_cloud_get_version", (DL_FUNC)&C_qrace_cloud_get_version, 0},
    {"C_qrace_cloud_list_operations", (DL_FUNC)&C_qrace_cloud_list_operations, 0},
    {"C_qrace_cloud_server_get_url", (DL_FUNC)&C_qrace_cloud_server_get_url, 1},
    {"C_qrace_cloud_server_start", (DL_FUNC)&C_qrace_cloud_server_start, 1},
    {"C_qrace_cloud_server_stop", (DL_FUNC)&C_qrace_cloud_server_stop, 1},
    {NULL, NULL, 0},
};
