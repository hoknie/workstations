# frozen_string_literal: true
# Run from the PhpStorm YAML watcher or manually with ruby schemas/sync_includes.rb.
require 'json'
require 'psych'
require 'pathname'
require 'tempfile'
require 'digest'
require 'find'

Encoding.default_external = Encoding::UTF_8
ROOT = Pathname.new(__dir__).parent.realpath
MAIN = ROOT + 'workspace.yaml'
BASE = JSON.parse((ROOT + 'workspace.schema.json').read)
DEFS = BASE.fetch('definitions')
SCHEMAS = ROOT + 'schemas'
GENERATED_NAME = /\A(env|services|scopes|resource|infrastructure|include-[a-f0-9]{16})\.schema\.json\z/
DIRECTIVE = /^#\s*yaml-language-server:\s*\$schema=(.+?)\s*$/

# Follow the object branch of an include, keeping ordinary validation unions intact.
def resolve(s)
  return {} unless s.is_a?(Hash)
  branches = s['anyOf'] || s['oneOf']
  return resolve(branches[1]) if branches&.first&.fetch('$ref', nil) == '#/definitions/includePath'
  return resolve(DEFS.fetch(s['$ref'].split('/').last)) if s['$ref']
  if s['allOf']&.size == 1 && s['allOf'][0]['$ref'] && !s['properties']
    return resolve(s['allOf'][0])
  end
  # Nullable tags and mixed string/object fields can hold nested mappings.
  if !s['type'] && branches
    object = branches.map { |branch| resolve(branch) }.find { |branch| branch['type'] == 'object' }
    return object if object
  end
  s
end

def schema_file(s)
  name = %w[env scopes services infrastructure].find { |k| resolve(BASE['properties'][k]) == s }
  name ||= 'resource' if s == DEFS['resource']
  name ||= "include-#{Digest::SHA256.hexdigest(JSON.generate(s))[0,16]}"
  SCHEMAS + "#{name}.schema.json"
end

def standalone(s)
  doc = { '$schema' => BASE.fetch('$schema') }.merge(s)
  refs = {}
  queue = [doc]
  until queue.empty?
    JSON.generate(queue.shift).scan(%r{"\$ref":"#/definitions/([^"]+)"}) do |name,|
      next if refs.key?(name)
      queue << (refs[name] = DEFS.fetch(name))
    end
  end
  doc['definitions'] = refs unless refs.empty?
  JSON.pretty_generate(doc) + "\n"
end

def parse_includes(file)
  text = file.read
  return unless text.include?('!include')
  Psych.parse(text)&.root
rescue Psych::SyntaxError
  # macOS libyaml rejects plain items like [i:kafka]. Quote only in the parse copy.
  normalized = text.gsub(/([\[,][ \t]*)([\w.-]+:[\w.:-]+)(?=[ \t]*[,\]])/, '\1"\2"')
  Psych.parse(normalized)&.root
end

# Read the YAML syntax tree only. Never instantiate tagged Ruby objects.
def visit(node, schema, file, targets)
  s = resolve(schema)
  return if s.empty? || !node
  case node
  when Psych::Nodes::Mapping
    node.children.each_slice(2) do |key, value|
      next unless key.scalar?
      child = s.fetch('properties', {})[key.value] || s['additionalProperties']
      visit(value, child, file, targets)
    end
  when Psych::Nodes::Sequence
    node.children.each { |item| visit(item, s['items'], file, targets) }
  when Psych::Nodes::Scalar
    return unless node.tag == '!include'
    path = (file.dirname + node.value).cleanpath
    return unless path.to_s.start_with?(ROOT.to_s + '/') && path.extname.match?(/\A\.ya?ml\z/i)
    return if path == MAIN || path.symlink?
    return if path.exist? && !path.file?
    # Check even missing targets for a symlink in an existing parent directory.
    parent = path.dirname.ascend.find { |dir| dir.exist? || dir.symlink? }
    return unless parent.directory? && parent.realpath == parent
    if targets.key?(path)
      abort "Conflicting schemas for #{path}" unless targets[path] == s
      return
    end
    targets[path] = s
    visit(parse_includes(path), s, path, targets) if path.file?
  end
end

# Seed only a new include. Choose one minimal branch, never every alternative.
def required_template(schema)
  s = resolve(schema)
  return s['const'] if s.key?('const')
  return s['default'] if s.key?('default')
  return s['enum'].first if s['enum']

  case s['type']
  when 'object'
    keys = Array(s['required']).dup
    ([s] + Array(s['allOf'])).each do |rule|
      keys |= Array(rule['required'])
      choices = rule['oneOf'] || rule['anyOf']
      next unless choices && choices.all? { |choice| choice['required'] }
      options = choices.map { |choice| choice['required'] }
      keys |= options.min_by do |option|
        missing = option - keys
        missing.sum do |key|
          child = resolve(s.dig('properties', key))
          1 + Array(child['required']).size
        end
      end
    end
    result = keys.to_h { |key| [key, required_template(s.dig('properties', key))] }
    # A new scopes document needs a default pointing to an actual registry entry.
    if s == resolve(BASE.dig('properties', 'scopes'))
      result['default'] = 'local'
      result['registry']['local'] = required_template(DEFS.fetch('scope')).merge('type' => 'local')
    end
    result
  when 'array'
    Array.new(s.fetch('minItems', 0)) { required_template(s['items']) }
  when 'boolean' then false
  when 'integer', 'number' then s.fetch('minimum', 0)
  else ''
  end
end

def update(file, old, text)
  return if text == old
  Tempfile.create('schema-sync', file.dirname.to_s) do |tmp|
    tmp.write(text)
    tmp.close
    File.chmod(old ? file.stat.mode & 0777 : 0644, tmp.path)
    if old
      abort "File changed: #{file}" if file.symlink? || file.read != old
      File.rename(tmp.path, file)
    else
      # Publish the complete header without replacing a concurrently created file.
      File.link(tmp.path, file)
    end
  end
  puts file
end

# Only remove byte-for-byte generator output. A matching filename alone is not proof.
def generated?(path, text)
  name = path.basename('.schema.json').to_s
  schema = case name
           when 'resource' then DEFS.fetch('resource')
           when /\Ainclude-/
             doc = JSON.parse(text)
             return false unless doc.is_a?(Hash)
             doc.reject { |key, _| %w[$schema definitions].include?(key) }
           else resolve(BASE.fetch('properties').fetch(name))
           end
  schema_file(schema) == path && standalone(schema) == text
rescue JSON::ParserError, KeyError
  false
end

def prune_schemas(active)
  candidates = SCHEMAS.children.select do |path|
    path.basename.to_s.match?(GENERATED_NAME) && !path.symlink? && path.file? && !active.include?(path)
  end
  return if candidates.empty?

  # Detached YAML files may still use a schema in the editor.
  Find.find(ROOT.to_s, ignore_error: false) do |name|
    file = Pathname.new(name)
    Find.prune if file.symlink? || file.basename.to_s == '.git'
    next unless file.extname.match?(/\A\.ya?ml\z/i) && file.file?
    file.each_line do |line|
      match = DIRECTIVE.match(line.delete_prefix("\uFEFF"))
      next unless match
      ref = match[1].split('#', 2).first
      candidates.delete((file.dirname + ref).cleanpath)
    end
    return if candidates.empty?
  end

  candidates.each do |path|
    text = path.read
    next unless generated?(path, text)
    next if path.symlink? || path.read != text
    path.unlink
    puts path
  end
end

File.open(__FILE__) do |lock|
  lock.flock(File::LOCK_EX)
  targets = {}
  visit(parse_includes(MAIN), BASE, MAIN, targets)
  active = []
  targets.each do |file, schema|
    dest = schema_file(schema)
    file.dirname.mkpath unless file.dirname.exist?
    next unless file.dirname.realpath == file.dirname && !file.symlink?
    old = file.exist? ? file.read : nil
    body = old.to_s.delete_prefix("\uFEFF")
    line = body.lines.first.to_s
    if (match = DIRECTIVE.match(line))
      # Leave schema directives from other tools or projects alone.
      prev = (file.dirname + match[1]).cleanpath
      next unless prev.dirname.basename.to_s == "schemas" && prev.basename.to_s.match?(GENERATED_NAME)
      body = body.delete_prefix(line)
    elsif body.match?(DIRECTIVE)
      next
    end
    # An empty YAML document parses as null. Repair old header-only files too.
    if old.nil?
      body = Psych.dump(required_template(schema)).sub(/\A---(?:\n| )/, '')
    elsif body.strip.empty? && schema['type'] == 'object' && required_template(schema) == {}
      body = old.include?("\r\n") ? "{}\r\n" : "{}\n"
    end
    active << dest
    update(dest, dest.exist? ? dest.read : nil, standalone(schema))
    rel = dest.relative_path_from(file.dirname).to_s
    rel = "./#{rel}" unless rel.start_with?('../')
    header = "# yaml-language-server: $schema=#{rel}"
    newline = old.to_s.include?("\r\n") ? "\r\n" : "\n"
    bom = old.to_s.start_with?("\uFEFF") ? "\uFEFF" : ''
    update(file, old, bom + header + newline + body)
  end
  prune_schemas(active)
end
