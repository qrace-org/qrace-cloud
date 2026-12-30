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

Gem::Specification.new do |spec|
  spec.name = 'qrace-cloud'
  spec.version = File.read("#{__dir__}/generated/qrace_cloud/api.rb", encoding: 'UTF-8')[/VERSION = '(.*)'/, 1]
  spec.summary = 'Shares quantum devices over the internet, and uses those that others share.'
  spec.authors = ['Chalmers Next Labs AB']
  spec.license = 'Apache-2.0'
  spec.homepage = 'https://qrace-org.github.io/qrace'
  spec.metadata = { 'source_code_uri' => 'https://github.com/qrace-org/qrace', 'rubygems_mfa_required' => 'true' }
  spec.required_ruby_version = '>= 3.2'
  # The library inside is built for each system, and on macOS for more than the version it is built on.
  spec.platform = Gem::Platform.local.dup.tap { |platform| platform.version = nil if platform.os == 'darwin' }
  spec.files = Dir.chdir(__dir__) { Dir['{lib,generated,native,examples}/**/*', 'README.md', 'LICENSE', 'NOTICE'] }
  # It comes with Ruby up to 3.4, and is a gem of its own after that.
  spec.add_dependency 'fiddle', '~> 1.1'
end
