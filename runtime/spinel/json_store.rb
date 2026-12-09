# frozen_string_literal: true
# Not in json_column: only an app whose model declares `store :col, coder: JSON` ships Rails' indifferent Hash.
require "json"

module ActiveSupport
  class HashWithIndifferentAccess < Hash
    # Rails' constructor: a Hash's entries and its defaults, or a plain default value.
    def initialize(constructor = nil)
      if constructor.respond_to?(:to_hash)
        super()
        update(constructor)
        hash = constructor.is_a?(Hash) ? constructor : constructor.to_hash
        self.default = hash.default unless hash.default.nil?
        self.default_proc = hash.default_proc if hash.default_proc
      elsif constructor.nil?
        super()
      else
        super(constructor)
      end
    end

    # Rails' `extractable_options?`: an indifferent Hash is a trailing options Hash too.
    def extractable_options?
      true
    end

    def self.[](*args)
      new.merge!(Hash[*args])
    end

    alias regular_writer []=
    private :regular_writer

    def []=(key, value)
      super(convert_key(key), convert_value(value, true))
    end
    alias store []=

    def [](key)
      super(convert_key(key))
    end

    def fetch(key, *extras, &block)
      super(convert_key(key), *extras, &block)
    end

    def dig(key, *rest)
      super(convert_key(key), *rest)
    end

    def key?(key)
      super(convert_key(key))
    end
    alias include? key?
    alias has_key? key?
    alias member? key?

    # Not left to Hash's: MRI's `fetch_values` looks keys up in C, past this class's `fetch`.
    def fetch_values(*keys, &block)
      keys.map { |key| fetch(key, &block) }
    end

    def values_at(*keys)
      keys.map { |key| self[key] }
    end

    def delete(key)
      super(convert_key(key))
    end

    # Rails' `update`: a key already here takes the block's answer for its old and new values.
    def update(*others, &block)
      others.each do |other|
        # Not `to_hash` for another indifferent Hash: that rebuilds its nested ones, and a copy is shallow in Rails.
        indifferent = other.is_a?(HashWithIndifferentAccess)
        (indifferent ? other : other.to_hash).each_pair do |key, value|
          value = block.call(convert_key(key), self[key], value) if block && key?(key)
          # Not converted again from another indifferent Hash: its values are already, and a copy shares them.
          regular_writer(convert_key(key), indifferent ? value : convert_value(value))
        end
      end
      self
    end
    alias merge! update

    def merge(*others, &block)
      dup.update(*others, &block)
    end

    # Rails' `reverse_merge`: the defaults' keys converted first, so this Hash's own values win under either spelling.
    def reverse_merge(other_hash)
      self.class.new(other_hash).merge!(self)
    end
    alias with_defaults reverse_merge

    def reverse_merge!(other_hash)
      replace(reverse_merge(other_hash))
    end
    alias with_defaults! reverse_merge!

    def replace(other_hash)
      super(self.class.new(other_hash))
    end

    # Rails' filters and transforms: an indifferent Hash again, its keys written through `[]=`.
    def select(*args, &block)
      return to_enum(:select) unless block
      dup.tap { |hash| hash.select!(*args, &block) }
    end
    alias filter select

    def reject(*args, &block)
      return to_enum(:reject) unless block
      dup.tap { |hash| hash.reject!(*args, &block) }
    end

    def transform_values(&block)
      return to_enum(:transform_values) unless block
      dup.tap { |hash| hash.transform_values!(&block) }
    end

    # Rails 8.1's: the whole Hash transformed first and then taken in, so keys that trade places keep their values.
    def transform_keys(mapping = nil, &block)
      return to_enum(:transform_keys) if mapping.nil? && !block
      self.class.new(mapping ? super(mapping, &block) : super(&block))
    end

    def transform_keys!(mapping = nil, &block)
      return to_enum(:transform_keys!) if mapping.nil? && !block
      transformed = transform_keys(mapping, &block)
      transformed.default = default
      transformed.default_proc = default_proc if default_proc
      replace(transformed)
      self
    end

    # Rails' `symbolize_keys`: a plain Hash, since an indifferent one would write the Symbols back as Strings.
    def symbolize_keys
      to_hash.transform_keys { |key| key.respond_to?(:to_sym) ? key.to_sym : key }
    end
    alias to_options symbolize_keys

    def compact
      dup.tap(&:compact!)
    end

    def slice(*keys)
      self.class.new(super(*keys.map { |key| convert_key(key) }))
    end

    def except(*keys)
      self.class.new(super(*keys.map { |key| convert_key(key) }))
    end

    def dup
      self.class.new(self)
    end

    def with_indifferent_access
      dup
    end

    def to_hash
      out = {}
      out.default = default
      out.default_proc = default_proc if default_proc
      each { |key, value| out[key] = plain(value) }
      out
    end

    private

    # Rails' `to_hash` conversion: nested indifferent Hashes, in Arrays too, become plain ones.
    def plain(value)
      case value
      when HashWithIndifferentAccess then value.to_hash
      when Array then value.map { |item| plain(item) }
      else value
      end
    end

    def convert_key(key)
      key.is_a?(Symbol) ? key.name : key
    end

    # Not map!: Spinel rebuilt the Array a map! answering untyped values wrote, and Rails' []= keeps the caller's.
    def convert_value(value, assignment = false)
      case value
      when HashWithIndifferentAccess then value
      when Hash then self.class.new(value)
      when Array
        return value.map { |item| convert_value(item) } unless assignment && !value.frozen?
        value.each_index { |i| value[i] = convert_value(value[i], true) }
        value
      else value
      end
    end
  end
end

module RoundhouseJsonColumn
  def self.load_store(serialized)
    decoded = serialized.nil? || serialized.empty? ? nil : JSON.parse(serialized)
    decoded.is_a?(Hash) ? ActiveSupport::HashWithIndifferentAccess.new(decoded) : ActiveSupport::HashWithIndifferentAccess.new
  end

  def self.dump_store(value)
    hash = value.is_a?(Hash) ? ActiveSupport::HashWithIndifferentAccess.new(value) : ActiveSupport::HashWithIndifferentAccess.new
    ActiveSupport::JSON.encode_without_escape(hash)
  end

  def self.hold_store(serialized, held)
    return held if held && held.from.equal?(serialized)
    Held.new(serialized, load_store(serialized))
  end

  # Not Rails' NULL for an empty Hash: the store's writer here writes `{}`, and an empty store over NULL is no change.
  def self.settle_store(serialized, held)
    return serialized unless held && held.from.equal?(serialized)
    value = held.value
    return serialized if serialized.nil? && value.empty?
    dumped = dump_store(value)
    return serialized if dumped == serialized
    held.from = dumped
  end
end
