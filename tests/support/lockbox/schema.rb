ActiveRecord::Schema.define do
  create_table(:accounts) { |t| t.string :name; t.text :secret_ciphertext; t.string :token_ciphertext; t.integer :level }
  create_table(:movers) { |t| t.string :name; t.string :pin; t.text :pin_ciphertext }
  create_table(:keepers) { |t| t.string :sealed; t.string :label }
end
