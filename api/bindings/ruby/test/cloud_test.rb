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
require 'open3'
require 'rbconfig'

require_relative 'utils/own_cloud'

# A program, a cloud of its own, and what goes between them.
class CloudTest < Minitest::Test
  EXAMPLE = File.expand_path('../examples/share_time.rb', __dir__)

  def test_a_program_asks_a_cloud
    ask_as_admin do |cloud|
      project = cloud.call('create_project', name: 'Notes ♫', owner_email: OwnCloud::ADMIN)

      changed = cloud.call('change_project', id: project['id'], description: 'On the engine')
      listed = cloud.call('list_projects', all: true, limit: 1)
      deleted = cloud.call('delete_project', id: project['id'])

      assert_equal ['Notes ♫', 'On the engine'], changed.values_at('name', 'description')
      assert_equal 1, listed['data'].length
      assert_nil deleted
    end
  end

  def test_circuits_are_checked_before_there_is_a_job
    ask_as_admin do |cloud|
      project = cloud.call('create_project', name: 'Bell pairs', owner_email: OwnCloud::ADMIN, qpu_seconds: 60)
      params = { circuits: [{ name: 'bell', qasm: 'h $0' }], shots: 1 }

      assert_refused(:not_found, 'there is no device') do
        cloud.call('check_circuits', name: 'loke', project_id: project['id'], params: params)
      end
    end
  end

  def test_what_a_cloud_gives_goes_into_a_file
    ask_as_admin do |cloud, own|
      file = "#{own.folder}/me.json"

      cloud.download('get_my_data', file)

      assert_equal OwnCloud::ADMIN, JSON.parse(File.read(file))['user']['email']
    end
  end

  def test_a_failure_says_what_and_why
    ask_as_admin do |cloud, own|
      assert_refused(:not_found, 'there is no project') { cloud.call('get_project', id: 'none') }
      assert_refused(:invalid_input, 'no operation') { cloud.call('get_projcet') }
      assert_refused(:invalid_input, 'it takes id') { cloud.call('get_project', nam: 1) }
      assert_refused(:invalid_input, 'download it') { cloud.call('get_data', id: 'none') }
      assert_refused(:io) { cloud.download('get_my_data', "#{own.folder}/missing/me.json") }
    end
  end

  def test_the_operations_say_what_they_take
    operations = Qrace::Cloud.list_operations.to_h { |operation| [operation['name'], operation] }

    assert_equal [['id'], 'file'], operations['get_data'].values_at('takes', 'gives')
    refute_empty operations['get_data']['does']
  end

  def test_a_token_is_for_jobs_unless_it_is_for_everything
    OwnCloud.serve do |own, server|
      cloud = Qrace::Cloud.new(server.url, token: Qrace::Cloud.create_token(own.config, 'ada@example.com', days: 1))

      assert_empty cloud.call('list_jobs')['data']
      assert_refused(:forbidden) { cloud.call('list_projects') }
      assert_refused(:unauthenticated) { Qrace::Cloud.new(server.url).call('list_jobs') }
    end
  end

  def test_a_cloud_is_there_until_it_is_stopped
    OwnCloud.serve do |own, server|
      cloud = Qrace::Cloud.new(server.url)
      asked = cloud.call('get_health')
      assert_refused(:unavailable, 'cannot serve on') { Qrace::Cloud::Server.start(own.config) }

      2.times { server.stop }

      assert_equal 'ok', asked['status']
      assert_refused(:unavailable) { cloud.call('get_health') }
    end
  end

  def test_a_configuration_that_makes_no_sense_is_refused
    assert_refused(:invalid_input, 'port') { Qrace::Cloud::Server.start('port = 1') }
  end

  def test_several_threads_ask_with_one_client
    ask_as_admin do |cloud|
      threads = Array.new(8) { Thread.new { cloud.call('get_me')['email'] } }

      assert_equal [OwnCloud::ADMIN], threads.map(&:value).uniq
    end
  end

  def test_a_client_that_is_closed_is_refused
    cloud = Qrace::Cloud.new('http://127.0.0.1:1')

    2.times { cloud.close }

    assert_raises(IOError) { cloud.call('get_health') }
  end

  def test_the_example_shares_time
    OwnCloud.prepare do |own|
      printed, status = Open3.capture2e(RbConfig.ruby, '-w', EXAMPLE, own.folder, own.port.to_s)

      assert_equal "Bell pairs has 60.0 seconds\nrefused: there is no project\n", printed
      assert_predicate status, :success?
    end
  end

  private

  # Gives a block a client of the administrator of a cloud that is served, and the cloud.
  def ask_as_admin
    OwnCloud.serve { |own, server| yield own.connect_as_admin(server), own }
  end

  # Checks that a block raises an error of a kind, and with these words in it.
  def assert_refused(kind, words = '', &)
    error = assert_raises(Qrace::Cloud::Error, &)
    assert_equal kind, error.kind
    assert_includes error.message, words
  end
end
