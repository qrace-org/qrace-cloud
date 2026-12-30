# This code is part of qrace.
#
# (C) Copyright Chalmers Next Labs AB 2026
#
# This code is licensed under the Apache License, Version 2.0. You may
# obtain a copy of this license in the LICENSE file in the root directory
# of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
#
# Any modifications or derivative works of this code must retain this
# copyright notice, and modified files need to carry a notice indicating
# that they have been altered from the originals.

require 'json'

module Qrace
  # A cloud at an address, asked with the token of one user. Several threads may use one at once.
  class Cloud
    # Makes ready to ask the cloud at `url`, such as `https://cloud.example.com`. Nothing is asked yet.
    #
    # The address may be without `https` on this machine only, as anyone on the way could read the `token`. Without a
    # token, a cloud can be asked little.
    def initialize(url, token: nil)
      @client = QraceCloudLayer.connect(url, token)
    end

    # Lists what a cloud can be asked, as a Hash for each operation: its `name`, what it `does`, the names of the
    # arguments that it `takes`, and whether it `gives` `nothing`, a `value` or a `file`.
    def self.list_operations = JSON.parse(QraceCloudLayer.list_operations)

    # Asks for an operation by its name, one of those that `list_operations` has, with what it takes as values that JSON
    # has: `call('get_device', name: 'loke')`. Gives what the cloud answers, or nil if it only says that it is done.
    #
    # Raises an Error if there is no such operation, or if the cloud does not do it.
    def call(operation, **arguments)
      JSON.parse(QraceCloudLayer.call_(@client, operation.to_s, JSON.generate(arguments)))
    end

    # Asks as `call` does, and writes what the cloud gives into a file: `download('get_data', 'job.npz', id: job_id)`
    # gets all that a job measured. If it fails, no file is left.
    def download(operation, file, **arguments)
      QraceCloudLayer.download(@client, operation.to_s, JSON.generate(arguments), file.to_s)
    end

    # Gives the memory of the client back now, and not once nothing holds it. A call after it is an IOError.
    def close = @client.close
  end
end
