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

#pragma once

#include <filesystem>
#include <optional>
#include <string>

#include <qrace_cloud/detail/generated.hpp>

namespace qrace::cloud {

/// A cloud at an address, asked with the token of one user. Several threads may use one. It can be moved, and not copied.
class Cloud {
public:
    /// Makes ready to ask the cloud at `url`, such as `https://cloud.example.com`. Nothing is asked yet. The address may
    /// be without `https` on this machine only, as anyone on the way could read the token. Without a token, a cloud can
    /// be asked little.
    explicit Cloud(const std::string& url, const std::optional<std::string>& token = std::nullopt)
        : handle_(generated::connect(url, token)) {}

    /// Asks for an operation by its name, one of those that `list_operations` lists, and gives what the cloud answers as
    /// the text of JSON: `null` if it only says that it is done. `arguments` is the text of a JSON object, such as
    /// `{"name": "loke"}` for `get_device`.
    std::string call(const std::string& operation, const std::string& arguments = "{}") const {
        return generated::call(handle_, operation, arguments).value();
    }

    /// Asks as `call` does, and writes what the cloud gives into a file, such as all that a job measured, with
    /// `get_data`. If it fails, no file is left.
    void download(
        const std::string& operation, const std::filesystem::path& file, const std::string& arguments = "{}") const {
        generated::download(handle_, operation, arguments, file.string());
    }

private:
    generated::Client handle_;
};

/// Lists what a cloud can be asked, as the text of a JSON array: for each operation its `name`, what it `does`, the names
/// of the arguments that it `takes`, and whether it `gives` `nothing`, a `value` or a `file`.
inline std::string list_operations() {
    return generated::list_operations().value();
}

}  // namespace qrace::cloud
