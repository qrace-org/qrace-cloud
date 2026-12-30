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
#
# Generated from the abi.json of qrace_cloud by qrace-control-bindgen. Do not edit.

require 'fiddle'

module QraceCloudLayer
  # The memory of one call: what C reads and writes, until it is freed.
  class Arena
    def initialize
      @addresses = []
    end

    # Memory of so many bytes, each of them 0, as its address.
    def allocate(size)
      address = Fiddle.malloc(size)
      @addresses << address
      Fiddle::Pointer.new(address)[0, size] = "\0" * size
      address
    end

    # A copy of the bytes, or a null pointer for none.
    def copy(bytes)
      return 0 if bytes.empty?

      address = Fiddle.malloc(bytes.bytesize)
      @addresses << address
      Fiddle::Pointer.new(address)[0, bytes.bytesize] = bytes
      address
    end

    # A copy of the text, or a null pointer for none.
    def copy_text(text)
      return 0 if text.nil?
      raise TypeError, "a text must be a String, not #{text.class}" unless text.is_a?(String)

      # A file that is read where no locale is set is said to be US-ASCII, whatever is in it.
      is_utf8 = [Encoding::UTF_8, Encoding::US_ASCII, Encoding::BINARY].include?(text.encoding)
      bytes = is_utf8 ? text.b : text.encode(Encoding::UTF_8).b
      raise ArgumentError, 'a text has a zero byte in it, which is where C would end it' if bytes.include?("\0")

      copy("#{bytes}\0".b)
    end

    # A copy of numbers, each as the block gives it, or a null pointer for none.
    def copy_numbers(values, format, &convert)
      copy(values.map(&convert).pack("#{format}*"))
    end

    # A copy of structs, each as the bytes the block gives, or a null pointer for none.
    def copy_structs(values, &convert)
      copy(values.map(&convert).join)
    end

    def free
      @addresses.each { |address| Fiddle.free(address) }
      @addresses.clear
    end
  end

  # What is only known to the library: a pointer to it, which is freed once nothing holds this, or by `close`.
  #
  # The library changes some through a pointer it takes for the only one, so a handle is used by one call at a
  # time, and one on another thread waits, unless several threads may read it.
  class NativeHandle
    def initialize(address)
      @address = address
      @lock = Thread::Mutex.new
      @released = Thread::ConditionVariable.new
      @user_count = 0
      @is_closed = false
      @finalizer = NativeHandle.make_finalizer(self.class::FREE, address)
      ObjectSpace.define_finalizer(self, @finalizer)
    end

    # What frees the handle, by `close` or once nothing holds it. It must not hold the handle itself, and it leaves
    # alone what a process has from the one it was forked from, which frees it there.
    def self.make_finalizer(free, address)
      owner = Process.pid
      proc { free.call(address) if address != 0 && Process.pid == owner }
    end

    def address
      raise IOError, "the #{self.class} is closed" if @is_closed

      @address
    end

    # Takes the handle for a call, once no other uses it.
    def take
      @lock.synchronize do
        @released.wait(@lock) while !@is_closed && !self.class::IS_SHARED && @user_count.positive?
        address
        @user_count += 1
      end
    end

    # Lets go of the handle after a call.
    def release
      @lock.synchronize do
        @user_count -= 1
        @released.broadcast
      end
    end

    # Frees what the handle points to, once the calls that use it are done. A call that still waits for it is refused.
    # Closing it twice is safe.
    def close
      Thread.handle_interrupt(Object => :never) do
        is_first = @lock.synchronize do
          was_closed = @is_closed
          @is_closed = true
          @released.broadcast
          @released.wait(@lock) while @user_count.positive?
          !was_closed
        end
        if is_first
          ObjectSpace.undefine_finalizer(self)
          @finalizer.call
        end
      end
      nil
    end

    # A copy would free what the first one points to. Ruby has given it the finalizer of that already.
    def initialize_copy(_other)
      ObjectSpace.undefine_finalizer(self)
      raise TypeError, "a #{self.class} cannot be copied"
    end
  end

  # Does a call with the handles it uses, and with an arena that is freed after it. Every call takes its handles in
  # the same order, that of their ids, so that no two wait for each other. What interrupts a thread, as `Timeout` does,
  # waits until the call is done, so that nothing the library gave is lost.
  def self.call(handles)
    Thread.handle_interrupt(Object => :never) do
      arena = Arena.new
      taken = []
      begin
        handles.compact.uniq.sort_by(&:object_id).each do |handle|
          handle.take
          taken << handle
        end
        yield arena
      ensure
        taken.each(&:release)
        arena.free
      end
    end
  end

  # Gives a handle back if it is of a class, or nil.
  def self.check_handle(handle, expected)
    raise TypeError, "expected #{expected}, not #{handle.class}" unless handle.nil? || handle.is_a?(expected)

    handle
  end

  # Gives a whole number back if C has room for it: it would else cut it off without a word.
  def self.check_range(value, least, most, name)
    raise TypeError, "`#{name}` must be an Integer, not #{value.class}" unless value.is_a?(Integer)
    raise RangeError, "`#{name}` must be from #{least} to #{most}, not #{value}" unless value.between?(least, most)

    value
  end

  # Gives a number as a Float. A text is none, though Ruby would read it as one.
  def self.check_number(value, name)
    raise TypeError, "`#{name}` must be a number, not #{value.class}" unless value.is_a?(Numeric)

    Float(value)
  end

  # The number that C has for one of the values of an enum.
  def self.get_number(choices, value, name)
    choices.fetch(value) do
      raise ArgumentError, "`#{name}` must be one of #{choices.keys.map(&:inspect).join(', ')}, not #{value.inspect}"
    end
  end

  # The value of an enum that C has a number for.
  def self.get_choice(choices, number)
    choices.key(number) || raise("the library gave #{number}, which is none of #{choices}: it is of another version")
  end

  # The length that arrays share. An empty one is left out, which the library sees as null.
  def self.get_length(name, *arrays)
    lengths = arrays.compact.map(&:length).reject(&:zero?).uniq
    return lengths.first || 0 if lengths.length <= 1

    raise ArgumentError, "the arrays that `#{name}` counts differ in length: #{lengths.join(' and ')}"
  end

  # The bytes of an array that is in place in a struct of C, which has room for `size` values. What is left of that
  # is 0.
  def self.pack_in_place(values, size, format, name, is_whole:, &convert)
    values ||= []
    if values.length > size || (is_whole && !values.empty? && values.length < size)
      raise ArgumentError, "`#{name}` takes #{is_whole ? '' : 'at most '}#{size} values, not #{values.length}"
    end

    values.map(&convert).pack(format * values.length)
  end

  def self.read_text(address)
    address.zero? ? nil : Fiddle::Pointer.new(address).to_s.force_encoding(Encoding::UTF_8)
  end

  # The bytes C points to. A null pointer is none, whatever the size.
  def self.read_bytes(address, size)
    address.zero? || size.zero? ? '' : Fiddle::Pointer.new(address)[0, size]
  end

  # The numbers C points to, each of so many bytes.
  def self.read_numbers(address, count, size, format)
    read_bytes(address, count * size).unpack("#{format}*")
  end

  # The bytes of each struct C points to.
  def self.read_structs(address, count, size)
    bytes = read_bytes(address, count * size)
    (0...(bytes.bytesize / size)).map { |index| bytes.byteslice(index * size, size) }
  end
end
